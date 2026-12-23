# Testnet evidence

Written by `web/cli.mjs` on 2026-12-23T14:23:11.418Z. Network: Stellar testnet.
Asset: native XLM through its asset contract `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`.
The vaults are test fixtures with deliberate bugs. Keys were throwaway and were not saved.
All amounts are read from the ledger after the fact. Actors' fees are paid by a separate
account, so a wallet change is exactly what the vault took or paid.

Contract code and vault instances were extended to live until about 2027-04-22.

| wasm | hash |
|---|---|
| naive vault | `671d43a370ad7494a62238f834684f68dd437c9998ce2b88c74c6bfe94b01277` |
| guarded vault | `5afc8e176a7f3548d70a9e0b8b2cf4c0fcd6fd5b089ced52627207761814b449` |

| vault | contract |
|---|---|
| unauthorized-redeem, naive | [`CAMCZTUT…`](https://stellar.expert/explorer/testnet/contract/CAMCZTUTEC5QLJE2GXWLXRKGMF7OZDMJRMBEWRUZK54J36ZMNIMK3ASP) `CAMCZTUTEC5QLJE2GXWLXRKGMF7OZDMJRMBEWRUZK54J36ZMNIMK3ASP` |
| unauthorized-redeem, guarded | [`CDNQHFOP…`](https://stellar.expert/explorer/testnet/contract/CDNQHFOP5QNTY73BXHJUNDS5PCHUUDEB7QBE6L452JHQRGZHQXXDAIM2) `CDNQHFOP5QNTY73BXHJUNDS5PCHUUDEB7QBE6L452JHQRGZHQXXDAIM2` |
| units-bug, naive | [`CCA7JGGD…`](https://stellar.expert/explorer/testnet/contract/CCA7JGGDCSM4JZAATUGZRG2J6WNUPVVDOQMF6AB32AVT63WCMZVLHI2E) `CCA7JGGDCSM4JZAATUGZRG2J6WNUPVVDOQMF6AB32AVT63WCMZVLHI2E` |
| units-bug, guarded | [`CAZRUEZG…`](https://stellar.expert/explorer/testnet/contract/CAZRUEZG2PNK36U5I37LE7A55NSQKEFCKZTRAOVTVFANMX7AIW5T3F22) `CAZRUEZG2PNK36U5I37LE7A55NSQKEFCKZTRAOVTVFANMX7AIW5T3F22` |
| rounding, naive | [`CDCT5EDH…`](https://stellar.expert/explorer/testnet/contract/CDCT5EDHN22WQ7W75AOFIAPPM3RMNRVHY77RIWUWGA53UJFUYQWS2JRM) `CDCT5EDHN22WQ7W75AOFIAPPM3RMNRVHY77RIWUWGA53UJFUYQWS2JRM` |
| rounding, guarded | [`CBCF3FRZ…`](https://stellar.expert/explorer/testnet/contract/CBCF3FRZETQKPTXMQ6DTZPOG6LAVLRW5ZLD5JSFZE4BXLODQ37Z7NEBT) `CBCF3FRZETQKPTXMQ6DTZPOG6LAVLRW5ZLD5JSFZE4BXLODQ37Z7NEBT` |

## A withdraw path that never checks the caller

Alice and Bob deposit 1000 each. Mallory, who has deposited nothing, calls express_redeem with Alice's shares.

| measured on testnet (XLM) | naive vault | guarded vault |
|---|---|---|
| XLM in the vault before the attack | 2000.0000000 | 2000.0000000 |
| XLM in the vault after the attack | 1000.0000000 | 2000.0000000 |
| Change in Mallory's wallet | +1000.0000000 | 0.0000000 |
| Change in Alice's wallet after they exit | −1000.0000000 | 0.0000000 |
| attack | succeeded | rejected: SharesTakenWithoutConsent |
| vault | `CAMCZTUTEC5QLJE2GXWLXRKGMF7OZDMJRMBEWRUZK54J36ZMNIMK3ASP` | `CDNQHFOP5QNTY73BXHJUNDS5PCHUUDEB7QBE6L452JHQRGZHQXXDAIM2` |

| side | what | result | transaction |
|---|---|---|---|
| naive | deploy a fresh naive vault (offset 3) | SUCCESS | [`9b64955550aff3c8a33638a66f3c03a0c79ab4eafa7a7d77a5d498e921eb0667`](https://stellar.expert/explorer/testnet/tx/9b64955550aff3c8a33638a66f3c03a0c79ab4eafa7a7d77a5d498e921eb0667) |
| guarded | deploy a fresh guarded vault (offset 3) | SUCCESS | [`f7de4d0bc42d4cf36f552ab43066577cd6c1ad83e8ec1d8b0c8f2b5ebf45651d`](https://stellar.expert/explorer/testnet/tx/f7de4d0bc42d4cf36f552ab43066577cd6c1ad83e8ec1d8b0c8f2b5ebf45651d) |
| naive | alice deposits 1000 | SUCCESS | [`99c568450c98016a529323c11c71fce54ddad777ebc7b0578bdbed1926417c2f`](https://stellar.expert/explorer/testnet/tx/99c568450c98016a529323c11c71fce54ddad777ebc7b0578bdbed1926417c2f) |
| guarded | alice deposits 1000 | SUCCESS | [`7b349f5f098b837798849f308ee90235e907d48c45d73afd397ca3b4072061c7`](https://stellar.expert/explorer/testnet/tx/7b349f5f098b837798849f308ee90235e907d48c45d73afd397ca3b4072061c7) |
| naive | bob deposits 1000 | SUCCESS | [`ffddb2fd77c536f8445a28dbd98c90682c9c9bdcaef767816cf6ac004e868990`](https://stellar.expert/explorer/testnet/tx/ffddb2fd77c536f8445a28dbd98c90682c9c9bdcaef767816cf6ac004e868990) |
| guarded | bob deposits 1000 | SUCCESS | [`909ce3b3cbae26f66e5c14cfb30719692866ce8a49d9f578f7347ef4eca6f844`](https://stellar.expert/explorer/testnet/tx/909ce3b3cbae26f66e5c14cfb30719692866ce8a49d9f578f7347ef4eca6f844) |
| naive | mallory calls express_redeem on alice's shares | SUCCESS | [`3c6691f94b98093c64bbc9b6f4e2cfb37046b8425d863ad15c0a91bd75601725`](https://stellar.expert/explorer/testnet/tx/3c6691f94b98093c64bbc9b6f4e2cfb37046b8425d863ad15c0a91bd75601725) |
| guarded | mallory calls express_redeem on alice's shares | FAILED #903 SharesTakenWithoutConsent | [`c5cc7646901091f190edd99d7407d2c40192665acb1922ddc1719efa7b88f887`](https://stellar.expert/explorer/testnet/tx/c5cc7646901091f190edd99d7407d2c40192665acb1922ddc1719efa7b88f887) |
| guarded | alice redeems what is left | SUCCESS | [`9a8b7377d9430284d7141450fed5f1d69b89ab1bf0f86e61f564219694d06e6b`](https://stellar.expert/explorer/testnet/tx/9a8b7377d9430284d7141450fed5f1d69b89ab1bf0f86e61f564219694d06e6b) |

## A custom exit that uses shares as assets

Alice and Bob deposit 1000 each, Mallory deposits 2 and calls emergency_exit with a correct signature.

| measured on testnet (XLM) | naive vault | guarded vault |
|---|---|---|
| XLM in the vault before the attack | 2002.0000000 | 2002.0000000 |
| XLM in the vault after the attack | 22.0000000 | 2002.0000000 |
| Change in Mallory's wallet | +1978.0000000 | 0.0000000 |
| Change in Alice's wallet after they exit | −989.0000000 | 0.0000000 |
| attack | succeeded | rejected: SharePriceDecreased |
| vault | `CCA7JGGDCSM4JZAATUGZRG2J6WNUPVVDOQMF6AB32AVT63WCMZVLHI2E` | `CAZRUEZG2PNK36U5I37LE7A55NSQKEFCKZTRAOVTVFANMX7AIW5T3F22` |

| side | what | result | transaction |
|---|---|---|---|
| naive | deploy a fresh naive vault (offset 3) | SUCCESS | [`e1ea9d4d25a94a89dd77060bbcc82e4fef43eac89677d1e2e14c03f428938a62`](https://stellar.expert/explorer/testnet/tx/e1ea9d4d25a94a89dd77060bbcc82e4fef43eac89677d1e2e14c03f428938a62) |
| guarded | deploy a fresh guarded vault (offset 3) | SUCCESS | [`b353040239ae38d43f83a5f3ad0fbd3dc34ae66cb7ec2e871231c1b074695b28`](https://stellar.expert/explorer/testnet/tx/b353040239ae38d43f83a5f3ad0fbd3dc34ae66cb7ec2e871231c1b074695b28) |
| guarded | alice deposits 1000 | SUCCESS | [`332d9ab6a705a4cfae3ba535ae484c5892940e70d95c8e24c12240ec7329a5ce`](https://stellar.expert/explorer/testnet/tx/332d9ab6a705a4cfae3ba535ae484c5892940e70d95c8e24c12240ec7329a5ce) |
| naive | alice deposits 1000 | SUCCESS | [`dea3d957510063bda5948535b71e3cb4463e176849fee1288cdecfc5f4423dcd`](https://stellar.expert/explorer/testnet/tx/dea3d957510063bda5948535b71e3cb4463e176849fee1288cdecfc5f4423dcd) |
| guarded | bob deposits 1000 | SUCCESS | [`bac0456ed881e06035fcb488a1798be87c25628fda210ea8079e4fa2f7dbe697`](https://stellar.expert/explorer/testnet/tx/bac0456ed881e06035fcb488a1798be87c25628fda210ea8079e4fa2f7dbe697) |
| naive | bob deposits 1000 | SUCCESS | [`952230afb0f3b9e6c4a40ea84ceb50f9d36bca6ac3918e7202770b876c91350e`](https://stellar.expert/explorer/testnet/tx/952230afb0f3b9e6c4a40ea84ceb50f9d36bca6ac3918e7202770b876c91350e) |
| guarded | mallory deposits 2 | SUCCESS | [`e08e032ede0e3e5398c03848ec99cb323eda1936ec95c351240bfa8e99a619cb`](https://stellar.expert/explorer/testnet/tx/e08e032ede0e3e5398c03848ec99cb323eda1936ec95c351240bfa8e99a619cb) |
| naive | mallory deposits 2 | SUCCESS | [`d3f42f80e77de674f87dead5a68da1f03ee5ea51400c485af28f48fce9717d86`](https://stellar.expert/explorer/testnet/tx/d3f42f80e77de674f87dead5a68da1f03ee5ea51400c485af28f48fce9717d86) |
| naive | mallory calls emergency_exit | SUCCESS | [`71e6c1c5633ac0121dd06cf10b0e67e49197019e86899be8bdf94320147fe5cc`](https://stellar.expert/explorer/testnet/tx/71e6c1c5633ac0121dd06cf10b0e67e49197019e86899be8bdf94320147fe5cc) |
| guarded | mallory calls emergency_exit | FAILED #901 SharePriceDecreased | [`9121642bf78d974d9230a795d55848663c4b91e328c88219a42e369ee7a5c79c`](https://stellar.expert/explorer/testnet/tx/9121642bf78d974d9230a795d55848663c4b91e328c88219a42e369ee7a5c79c) |
| naive | alice redeems what is left | SUCCESS | [`9ff483330ce43ad445fd17c51ac19784cf287eea84d84739067f139afccd3c3e`](https://stellar.expert/explorer/testnet/tx/9ff483330ce43ad445fd17c51ac19784cf287eea84d84739067f139afccd3c3e) |
| guarded | mallory redeems what is left | SUCCESS | [`c886bc1e474f81cfeb57570d2060347c4ee6e025e67049941d383834a025a9a5`](https://stellar.expert/explorer/testnet/tx/c886bc1e474f81cfeb57570d2060347c4ee6e025e67049941d383834a025a9a5) |
| guarded | alice redeems what is left | SUCCESS | [`947ff2469bf33119d0a6badd18239d125855df10655a27151ff7280e8a2b426c`](https://stellar.expert/explorer/testnet/tx/947ff2469bf33119d0a6badd18239d125855df10655a27151ff7280e8a2b426c) |

## Rounding loss at the default decimals offset of 0

Library entry points only. Trudy raises the share price to 100 XLM, then three users deposit 199 each and get one share each.

| measured on testnet (XLM) | naive vault | guarded vault |
|---|---|---|
| XLM in the vault before the deposits | 1099.9999999 | 1099.9999999 |
| XLM in the vault after the deposits | 1696.9999999 | 1099.9999999 |
| Change in Trudy's wallet after they exit | +112.1428572 | −99.9999999 |
| Change in Erin's wallet after they exit | −77.7857143 | 0.0000000 |
| attack | succeeded | rejected: ExchangeLossTooHigh |
| vault | `CDCT5EDHN22WQ7W75AOFIAPPM3RMNRVHY77RIWUWGA53UJFUYQWS2JRM` | `CBCF3FRZETQKPTXMQ6DTZPOG6LAVLRW5ZLD5JSFZE4BXLODQ37Z7NEBT` |

| side | what | result | transaction |
|---|---|---|---|
| naive | deploy a fresh naive vault (offset 0) | SUCCESS | [`aa8009cecb14c8da72bca324b7d3601cb2d2254f36737a4d6e2c8f6529ba27e9`](https://stellar.expert/explorer/testnet/tx/aa8009cecb14c8da72bca324b7d3601cb2d2254f36737a4d6e2c8f6529ba27e9) |
| guarded | deploy a fresh guarded vault (offset 0) | SUCCESS | [`f4c0a4a7dabc56d378b5812fc8ad1dc548742d4a43a44004323caeb589f28651`](https://stellar.expert/explorer/testnet/tx/f4c0a4a7dabc56d378b5812fc8ad1dc548742d4a43a44004323caeb589f28651) |
| naive | trudy takes 10 shares | SUCCESS | [`bf63e24736a4bd69d031b84f70f2f41e6122635abbf7d65aa13d16c2b14def65`](https://stellar.expert/explorer/testnet/tx/bf63e24736a4bd69d031b84f70f2f41e6122635abbf7d65aa13d16c2b14def65) |
| guarded | trudy takes 10 shares | SUCCESS | [`b14085206e431ee5ebf5562e2ca8b8a2eba289e27a4ec74ef1f79a81a0bb0896`](https://stellar.expert/explorer/testnet/tx/b14085206e431ee5ebf5562e2ca8b8a2eba289e27a4ec74ef1f79a81a0bb0896) |
| naive | trudy sends assets straight to the vault | SUCCESS | [`7df8e6066eb94aece9d0ed9cfca3dd0db7046f087f938bf497a9737f5dbe2bad`](https://stellar.expert/explorer/testnet/tx/7df8e6066eb94aece9d0ed9cfca3dd0db7046f087f938bf497a9737f5dbe2bad) |
| guarded | trudy sends assets straight to the vault | SUCCESS | [`5e472b25134ee016cfdd2f66010b0d697d648ee35ea23d7fa3b466f795eefc25`](https://stellar.expert/explorer/testnet/tx/5e472b25134ee016cfdd2f66010b0d697d648ee35ea23d7fa3b466f795eefc25) |
| naive | carol deposits 199 | SUCCESS | [`2a30a5d587cdb614966250256a76d442886db3a79fe8bbd882b9648c1ec38354`](https://stellar.expert/explorer/testnet/tx/2a30a5d587cdb614966250256a76d442886db3a79fe8bbd882b9648c1ec38354) |
| guarded | carol deposits 199 | FAILED #902 ExchangeLossTooHigh | [`c47ee343d05ba5fe769c92a80da93ae87b927bcbd657673b71866d1efc522323`](https://stellar.expert/explorer/testnet/tx/c47ee343d05ba5fe769c92a80da93ae87b927bcbd657673b71866d1efc522323) |
| naive | dave deposits 199 | SUCCESS | [`ed13b143aa7d4e95832f23a6938e9c92b7d9809c52321e5e2618d04efe512ebe`](https://stellar.expert/explorer/testnet/tx/ed13b143aa7d4e95832f23a6938e9c92b7d9809c52321e5e2618d04efe512ebe) |
| guarded | dave deposits 199 | FAILED #902 ExchangeLossTooHigh | [`4220b2e6c1afcd534f12a0d75a3503054d74ec4c59087c00affb916c0248c34c`](https://stellar.expert/explorer/testnet/tx/4220b2e6c1afcd534f12a0d75a3503054d74ec4c59087c00affb916c0248c34c) |
| guarded | erin deposits 199 | FAILED #902 ExchangeLossTooHigh | [`07cd2eb3aa6df78fb4cedf2f0f6efe6548b25ec443b03924ad20728b25c6920f`](https://stellar.expert/explorer/testnet/tx/07cd2eb3aa6df78fb4cedf2f0f6efe6548b25ec443b03924ad20728b25c6920f) |
| naive | erin deposits 199 | SUCCESS | [`64262bc3a3fc1ada5ec583869dec62f4398ecd926aae4d54d5ce161d170cc88d`](https://stellar.expert/explorer/testnet/tx/64262bc3a3fc1ada5ec583869dec62f4398ecd926aae4d54d5ce161d170cc88d) |
| naive | trudy redeems what is left | SUCCESS | [`030e07dc78aed991be60d87ffccc66099c06b167e98399fd47073fd5fcad86d0`](https://stellar.expert/explorer/testnet/tx/030e07dc78aed991be60d87ffccc66099c06b167e98399fd47073fd5fcad86d0) |
| guarded | trudy redeems what is left | SUCCESS | [`353a0b50ae1e3716f6bf6b207d06453cd521f37f0fe848cdbcaea6661c99ad47`](https://stellar.expert/explorer/testnet/tx/353a0b50ae1e3716f6bf6b207d06453cd521f37f0fe848cdbcaea6661c99ad47) |
| naive | erin redeems what is left | SUCCESS | [`8991e261781bc1780eee8513e3cfdb0069a3a642fcdbba1351a5e7285b9b84f2`](https://stellar.expert/explorer/testnet/tx/8991e261781bc1780eee8513e3cfdb0069a3a642fcdbba1351a5e7285b9b84f2) |
