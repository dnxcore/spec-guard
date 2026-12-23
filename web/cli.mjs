// Redeploys everything on Stellar TESTNET and records fresh evidence. Run it
// through `./demo.sh testnet`, which builds the contracts first. Use it again if
// testnet is reset. The network is fixed to testnet.
//
//   node cli.mjs               upload, deploy, attack, extend lifetimes, record
//   node cli.mjs --no-record   the same, but leave the recorded files alone
import { createHash } from 'node:crypto';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  Address,
  BASE_FEE,
  Contract,
  Operation,
  SorobanDataBuilder,
  TransactionBuilder,
  xdr,
} from '@stellar/stellar-sdk';
import {
  ASSET,
  EXPLORER,
  PASSPHRASE,
  SCENARIOS,
  XLM,
  formatXlm,
  friendbot,
  retry,
  runScenario,
  send,
  sendClassic,
  server,
  view,
} from './src/lab.js';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const RECORD = !process.argv.includes('--no-record');
const LEDGERS_PER_DAY = 17_280;
const LIFETIME_DAYS = 120;

const bigints = (_key, value) => (typeof value === 'bigint' ? value.toString() : value);
const transactions = [];
const record = (scenario) => (side, entry) => {
  transactions.push({ scenario, side, ...entry });
  const note = entry.error ? `  ${entry.error}` : '';
  console.log(`  ${entry.status === 'FAILED' ? 'rejected' : 'ok      '}  ${side.padEnd(7)} ${entry.label}${note}  ${entry.hash}`);
};

/** Testnet rent can exceed one friendbot grant, so merge more grants in. */
async function topUp(payer, minimumXlm) {
  const balance = () => view(payer, ASSET, 'balance', new Address(payer.publicKey()).toScVal());
  while ((await balance()) < BigInt(minimumXlm) * XLM) {
    const donor = await friendbot('donor');
    await sendClassic('merge a friendbot grant', donor, Operation.accountMerge({ destination: payer.publicKey() }));
  }
}

async function upload(name, payer, log) {
  const wasm = await readFile(join(ROOT, `target/wasm32v1-none/release/${name}.wasm`));
  const hash = createHash('sha256').update(wasm).digest();
  const key = xdr.LedgerKey.contractCode(new xdr.LedgerKeyContractCode({ hash }));
  const { entries } = await retry('look up wasm', () => server.getLedgerEntries(key));
  if (entries.length === 0) {
    await send(`upload ${name}.wasm`, payer, Operation.uploadContractWasm({ wasm }), { log });
  } else {
    console.log(`  ${name}.wasm is already on testnet`);
  }
  return { hash: hash.toString('hex'), key };
}

/** Extends ledger entries to about `LIFETIME_DAYS` days from now. */
async function extend(label, payer, keys, log) {
  const { sequence } = await retry('latest ledger', () => server.getLatestLedger());
  const target = sequence + LIFETIME_DAYS * LEDGERS_PER_DAY;
  const stale = async () => {
    const { entries } = await retry('read lifetimes', () => server.getLedgerEntries(...keys));
    return entries.map((entry) => entry.liveUntilLedgerSeq);
  };
  if ((await stale()).some((until) => until < target - LEDGERS_PER_DAY)) {
    const account = await retry('load account', () => server.getAccount(payer.publicKey()));
    const tx = new TransactionBuilder(account, {
      fee: BASE_FEE,
      networkPassphrase: PASSPHRASE,
    })
      .addOperation(Operation.extendFootprintTtl({ extendTo: LIFETIME_DAYS * LEDGERS_PER_DAY }))
      .setSorobanData(new SorobanDataBuilder().setReadOnly(keys).build())
      .setTimeout(120)
      .build();
    const prepared = await server.prepareTransaction(tx);
    prepared.sign(payer);
    const sent = await server.sendTransaction(prepared);
    let result;
    do {
      await new Promise((resolve) => setTimeout(resolve, 1500));
      result = await retry(label, () => server.getTransaction(sent.hash));
    } while (result.status === 'NOT_FOUND');
    if (result.status !== 'SUCCESS') throw new Error(`${label}: ${result.status}`);
    log({ label, hash: sent.hash, status: 'SUCCESS' });
  }
  return Math.min(...(await stale()));
}

function markdown(evidence) {
  const link = (kind, id) => `[\`${id.slice(0, 8)}…\`](${EXPLORER}/${kind}/${id})`;
  const scenarios = SCENARIOS.map((scenario) => {
    const result = evidence.scenarios[scenario.id];
    const rows = scenario.rows.map(
      ([key, label, signed]) =>
        `| ${label} | ${formatXlm(result.naive.values[key], { sign: signed })} | ${formatXlm(result.guarded.values[key], { sign: signed })} |`,
    );
    return `## ${scenario.title}

${scenario.story}

| measured on testnet (XLM) | naive vault | guarded vault |
|---|---|---|
${rows.join('\n')}
| attack | succeeded | rejected: ${result.guarded.rejected} |
| vault | \`${result.naive.vault}\` | \`${result.guarded.vault}\` |

| side | what | result | transaction |
|---|---|---|---|
${evidence.transactions
  .filter((t) => t.scenario === scenario.id)
  .map((t) => `| ${t.side} | ${t.label} | ${t.status}${t.error ? ` ${t.error}` : ''} | [\`${t.hash}\`](${EXPLORER}/tx/${t.hash}) |`)
  .join('\n')}
`;
  });
  return `# Testnet evidence

Written by \`web/cli.mjs\` on ${evidence.date}. Network: Stellar testnet.
Asset: native XLM through its asset contract \`${evidence.asset}\`.
The vaults are test fixtures with deliberate bugs. Keys were throwaway and were not saved.
All amounts are read from the ledger after the fact. Actors' fees are paid by a separate
account, so a wallet change is exactly what the vault took or paid.

Contract code and vault instances were extended to live until about ${evidence.liveUntil}.

| wasm | hash |
|---|---|
| naive vault | \`${evidence.wasm.naive}\` |
| guarded vault | \`${evidence.wasm.guarded}\` |

| vault | contract |
|---|---|
${Object.entries(evidence.scenarios)
  .flatMap(([id, r]) => ['naive', 'guarded'].map((side) => `| ${id}, ${side} | ${link('contract', r[side].vault)} \`${r[side].vault}\` |`))
  .join('\n')}

${scenarios.join('\n')}`;
}

async function main() {
  const network = await server.getNetwork();
  if (network.passphrase !== PASSPHRASE) throw new Error('not testnet, refusing to run');

  const payer = await friendbot('payer');
  console.log('Uploading the contracts');
  await topUp(payer, 25_000);
  const naive = await upload('naive_vault', payer, record('setup').bind(null, 'naive'));
  const guarded = await upload('guarded_vault', payer, record('setup').bind(null, 'guarded'));
  const wasm = { naive: naive.hash, guarded: guarded.hash };

  const scenarios = {};
  for (const scenario of SCENARIOS) {
    console.log(`\n${scenario.title}`);
    await topUp(payer, 8_000);
    scenarios[scenario.id] = await runScenario(scenario, { wasm, payer, log: record(scenario.id) });
  }

  console.log('\nExtending lifetimes');
  await topUp(payer, 40_000);
  const vaults = Object.values(scenarios).flatMap((r) => [r.naive.vault, r.guarded.vault]);
  const keys = [naive.key, guarded.key, ...vaults.map((id) => new Contract(id).getFootprint())];
  const until = await extend('extend code and vault lifetimes', payer, keys, record('setup').bind(null, 'both'));
  const { sequence } = await server.getLatestLedger();
  const liveUntil = new Date(Date.now() + ((until - sequence) / LEDGERS_PER_DAY) * 86_400_000)
    .toISOString()
    .slice(0, 10);
  console.log(`  alive until about ${liveUntil}`);

  const evidence = {
    date: new Date().toISOString(),
    network: 'testnet',
    asset: ASSET,
    wasm,
    liveUntilLedger: until,
    liveUntil,
    scenarios,
    transactions,
  };
  console.log('\n', JSON.stringify(Object.fromEntries(Object.entries(scenarios).map(([id, r]) => [id, { naive: r.naive.values, guarded: r.guarded.values }])), bigints, 1));
  if (RECORD) {
    await mkdir(join(ROOT, 'docs/testnet'), { recursive: true });
    await writeFile(join(ROOT, 'docs/testnet/EVIDENCE.md'), markdown(evidence));
    await writeFile(join(ROOT, 'web/src/deployment.json'), `${JSON.stringify(evidence, bigints, 2)}\n`);
    console.log('Recorded in docs/testnet/EVIDENCE.md and web/src/deployment.json');
  }
}

await main();
