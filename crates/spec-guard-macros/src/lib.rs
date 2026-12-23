//! `#[guarded]`: wraps every public function of a contract `impl` block in
//! `spec_guard::checked`. Use it through the `spec-guard` crate.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{
    parse_macro_input, parse_quote, Attribute, Error, FnArg, Ident, ImplItem, ImplItemFn, ItemImpl,
    Pat, Path, Type, Visibility,
};

/// Guards every `pub fn` in the block it is put on.
///
/// Put it above `#[contractimpl]`. Each function is guarded unless it says
/// `#[unguarded]`, so a function added later is covered without anyone
/// remembering to cover it. The constructor is left alone.
///
/// * The accounts the guard watches are the function's `Address` arguments.
/// * `#[signer(name)]` says which argument authorizes the call. The guard calls
///   `require_auth` on it, so the function body must not do so again. A function
///   without it may not take shares or assets from anyone.
/// * `#[guarded(MyRules)]` chooses the `spec_guard::Rules`; bare `#[guarded]`
///   uses `spec_guard::Standard`.
#[proc_macro_attribute]
pub fn guarded(args: TokenStream, input: TokenStream) -> TokenStream {
    let rules: Path = if args.is_empty() {
        parse_quote!(::spec_guard::Standard)
    } else {
        parse_macro_input!(args as Path)
    };
    let mut block = parse_macro_input!(input as ItemImpl);

    if block.trait_.is_some() {
        return Error::new_spanned(
            &block.self_ty,
            "#[guarded] goes on an inherent impl block; for the vault's own entry points set \
             `type ContractType = spec_guard::Guarded`",
        )
        .to_compile_error()
        .into();
    }

    for item in &mut block.items {
        if let ImplItem::Fn(function) = item {
            if let Err(error) = guard_function(function, &rules) {
                return error.to_compile_error().into();
            }
        }
    }

    quote!(#block).into()
}

/// Removes `#[name]` or `#[name(..)]` from a function and returns it.
fn take_attribute(attributes: &mut Vec<Attribute>, name: &str) -> Option<Attribute> {
    let index = attributes.iter().position(|a| a.path().is_ident(name))?;
    Some(attributes.remove(index))
}

fn guard_function(function: &mut ImplItemFn, rules: &Path) -> syn::Result<()> {
    let unguarded = take_attribute(&mut function.attrs, "unguarded");
    let signer = take_attribute(&mut function.attrs, "signer")
        .map(|attribute| attribute.parse_args::<Ident>())
        .transpose()?;

    let public = matches!(function.vis, Visibility::Public(_));
    if unguarded.is_some() || !public || function.sig.ident == "__constructor" {
        return match signer {
            Some(name) => Err(Error::new_spanned(
                name,
                "#[signer] only works on a guarded function",
            )),
            None => Ok(()),
        };
    }

    let mut env = None;
    let mut accounts = Vec::new();
    let mut signer_account = None;
    for argument in &function.sig.inputs {
        let FnArg::Typed(argument) = argument else {
            continue;
        };
        let type_name = last_type_name(&argument.ty);
        if !matches!(
            type_name.as_deref(),
            Some("Env" | "Address" | "MuxedAddress")
        ) {
            continue;
        }
        let Pat::Ident(pattern) = argument.pat.as_ref() else {
            return Err(Error::new_spanned(
                &argument.pat,
                "#[guarded] needs a plain argument name here",
            ));
        };
        let name = pattern.ident.clone();
        let account = match type_name.as_deref() {
            Some("Env") => {
                env = Some(name);
                continue;
            }
            Some("MuxedAddress") => quote!(#name.address()),
            _ => quote!(::core::clone::Clone::clone(&#name)),
        };
        if signer.as_ref() == Some(&name) {
            signer_account = Some(account.clone());
        }
        accounts.push(account);
    }

    let env = env.ok_or_else(|| {
        Error::new(
            Span::call_site(),
            format!(
                "guarded function `{}` needs an `Env` argument",
                function.sig.ident
            ),
        )
    })?;
    let signer_value = match (&signer, signer_account) {
        (None, _) => quote!(::core::option::Option::None),
        (Some(_), Some(account)) => quote!(::core::option::Option::Some(#account)),
        (Some(name), None) => {
            return Err(Error::new_spanned(
                name,
                "#[signer] must name an `Address` argument of this function",
            ))
        }
    };

    let body = &function.block;
    function.block = parse_quote!({
        let __accounts: &[::soroban_sdk::Address] = &[#(#accounts),*];
        let __signer: ::core::option::Option<::soroban_sdk::Address> = #signer_value;
        if let ::core::option::Option::Some(signer) = &__signer {
            signer.require_auth();
        }
        ::spec_guard::checked::<#rules, _>(&#env, __signer.as_ref(), __accounts, || #body)
    });
    Ok(())
}

fn last_type_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Reference(reference) => last_type_name(&reference.elem),
        Type::Path(path) => path.path.segments.last().map(|s| s.ident.to_string()),
        _ => None,
    }
}
