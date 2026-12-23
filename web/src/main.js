import deployment from './deployment.json';
import { EXPLORER, SCENARIOS, formatXlm, friendbot, runScenario } from './lab.js';

const SIDES = [
  ['naive', 'Naive vault', 'OpenZeppelin vault + the team’s code'],
  ['guarded', 'Guarded vault', 'The same code, with Spec-Guard on'],
];

/** Builds an element. Strings become text nodes, so nothing is parsed as HTML. */
function el(tag, attributes = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children.flat().filter((child) => child !== null && child !== undefined));
  return node;
}

const link = (kind, id, text) =>
  el('a', { href: `${EXPLORER}/${kind}/${id}`, target: '_blank', rel: 'noreferrer' }, text);

function transactionLine({ label, hash, status, error }) {
  const rejected = status === 'FAILED';
  return el(
    'li',
    rejected ? { class: 'rejected' } : {},
    el('span', {}, label),
    error ? el('strong', {}, ` rejected: ${error} `) : ' ',
    link('tx', hash, `${hash.slice(0, 8)}…`),
  );
}

function verdict(side, rejected) {
  if (side === 'naive') return el('p', { class: 'verdict bad' }, 'Attack succeeded');
  return el('p', { class: 'verdict good' }, `Attack reverted: ${rejected}`);
}

/** One side's measured numbers, verdict and vault link. */
function outcome(scenario, side, result) {
  const rows = scenario.rows.map(([key, label, signed]) => {
    const value = BigInt(result.values[key]);
    const tone = !signed || value === 0n ? '' : value > 0n ? 'up' : 'down';
    return el(
      'tr',
      {},
      el('th', { scope: 'row' }, label),
      el('td', tone ? { class: tone } : {}, formatXlm(value, { sign: signed })),
    );
  });
  return [
    verdict(side, result.rejected),
    el('table', {}, el('tbody', {}, rows)),
    el('p', { class: 'vault' }, 'Contract ', link('contract', result.vault, `${result.vault.slice(0, 10)}…`)),
  ];
}

let payer;
const buttons = [];

async function run(scenario, view) {
  buttons.forEach((button) => (button.disabled = true));
  view.status.textContent = 'Running on testnet…';
  view.status.className = 'status';
  view.source.textContent = 'This run, from your browser:';
  for (const [side] of SIDES) {
    view[side].outcome.replaceChildren(el('p', { class: 'verdict' }, 'Running…'));
    view[side].log.replaceChildren();
  }
  try {
    payer ??= await friendbot('fee payer');
    const result = await runScenario(scenario, {
      wasm: deployment.wasm,
      payer,
      log: (side, entry) => view[side].log.append(transactionLine(entry)),
    });
    for (const [side] of SIDES) {
      view[side].outcome.replaceChildren(...outcome(scenario, side, result[side]));
    }
    view.status.textContent = 'Done. Every transaction listed below links to the explorer.';
  } catch (error) {
    view.status.textContent = `The run stopped: ${error.message}. Testnet may be busy or reset; try again, or redeploy with ./demo.sh testnet.`;
    view.status.className = 'status error';
  } finally {
    buttons.forEach((button) => (button.disabled = false));
  }
}

function scenarioSection(scenario, index) {
  const recorded = deployment.scenarios[scenario.id];
  const button = el('button', { type: 'button' }, 'Run on testnet');
  buttons.push(button);
  const view = {
    status: el('p', { class: 'status', 'aria-live': 'polite' }),
    source: el('p', { class: 'source' }, `Recorded run of ${deployment.date.slice(0, 10)}:`),
  };
  const columns = SIDES.map(([side, name, detail]) => {
    const history = deployment.transactions.filter((t) => t.scenario === scenario.id && t.side === side);
    view[side] = {
      outcome: el('div', {}, outcome(scenario, side, recorded[side])),
      log: el('ol', {}, history.map(transactionLine)),
    };
    return el(
      'div',
      { class: `side ${side}` },
      el('h3', {}, name),
      el('p', { class: 'detail' }, detail),
      view[side].outcome,
      el('details', {}, el('summary', {}, 'Transactions'), view[side].log),
    );
  });
  button.addEventListener('click', () => {
    for (const details of section.querySelectorAll('details')) details.open = true;
    run(scenario, view);
  });
  const section = el(
    'section',
    { id: scenario.id },
    el('div', { class: 'title' }, el('h2', {}, `${index + 1}. ${scenario.title}`), button),
    el('p', {}, scenario.story),
    view.status,
    view.source,
    el('div', { class: 'columns' }, columns),
  );
  return section;
}

document.querySelector('#scenarios').append(...SCENARIOS.map(scenarioSection));
document.querySelector('#footer').append(
  el(
    'p',
    {},
    'Amounts are testnet XLM read from the ledger. A wallet change is the balance after minus the balance before; a separate account pays the fees. ',
    'Deployed contract code is kept alive until about ',
    deployment.liveUntil,
    '.',
  ),
);
