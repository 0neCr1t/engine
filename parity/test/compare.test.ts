import assert from 'node:assert/strict';
import { after, afterEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { startBridge } from '../src/bridge.ts';
import { choose, seededDecision, seedFor } from '../src/choices.ts';
import { compareBattle, DEFAULT_LEAF_BUDGET } from '../src/compare.ts';
import type { BattleInput, DecisionPair, DivergenceKind, EngineAnswer, EngineBridge } from '../src/types.ts';
import { compareMirror, everyBranch, fakeBridge, signaturesOf } from './support/mirror-bridge.ts';
import { battleInput, play, pokemon, PREVIEW } from './support/showdown-battle.ts';

const extension = process.platform === 'win32' ? '.exe' : '';
const executable =
  process.env.PARITY_BRIDGE ?? fileURLToPath(new URL(`../bridge/target/release/parity-bridge${extension}`, import.meta.url));
const proxy = fileURLToPath(new URL('./support/proxy-bridge.ts', import.meta.url));
const options = { leafBudget: DEFAULT_LEAF_BUDGET };
const quiet = 'move 1, move 1';

const agreed: BattleInput = {
  ...battleInput(
    [pokemon('Charizard', ['willowisp', 'aerialace']), pokemon('Torkoal', ['irondefense', 'protect'])],
    [pokemon('Umbreon', ['irondefense', 'taunt']), pokemon('Snorlax', ['irondefense', 'protect'])],
  ),
  decisions: [PREVIEW, ['move 1 1, move 1', quiet]],
};
const random: BattleInput = { ...agreed, decisions: undefined, maxTurns: 4 };

const bridge = await startBridge(executable);
const opened: EngineBridge[] = [];
after(() => bridge.close());
afterEach(async () => {
  for (const item of opened.splice(0)) await item.close();
});

async function startProxy(fault: string, timeoutMs?: number): Promise<EngineBridge> {
  Object.assign(process.env, { PARITY_REAL_BRIDGE: executable, PARITY_PROXY_FAULT: fault, PARITY_PROXY_ONLY: '' });
  const faulty = await startBridge(proxy, timeoutMs);
  opened.push(faulty);
  return faulty;
}

const compareAgreed = (engine: EngineBridge) => compareBattle(agreed, engine, { ...options, onlyDecision: 1 });

test('the real engine agrees with Showdown on a simple decision', async () => {
  const result = await compareAgreed(bridge);
  assert.deepEqual(signaturesOf(result), []);
  assert.ok(result.stats.probabilityChecks > 0);
  assert.equal(result.stats.inconclusiveChecks, 0);
  assert.deepEqual([result.stats.comparedDecisions, result.stats.uncomparedDecisions], [1, 0]);
});

for (const [fault, kind] of Object.entries<DivergenceKind>({
  'remove-option': 'options',
  'change-outcome': 'outcome',
  'move-probability': 'probability',
  panic: 'engine-panic',
  crash: 'engine-crash',
})) {
  test(`a deliberate error is detected with its own kind only: ${fault}`, async () => {
    const result = await compareAgreed(await startProxy(fault));
    assert.deepEqual([...new Set(result.divergences.map((divergence) => divergence.kind))], [kind]);
    assert.deepEqual(result.comparatorErrors, []);
  });
}

test('an engine that does not answer in time is a divergence', async () => {
  const result = await compareAgreed(await startProxy('hang', 500));
  assert.deepEqual(result.divergences.map(({ kind }) => kind), ['engine-timeout']);
  assert.deepEqual([result.stats.comparedDecisions, result.stats.uncomparedDecisions], [0, 1]);
});

test('the result only has what the engine answers wrongly and the comparison goes on', async () => {
  const failures: EngineAnswer[] = [
    { kind: 'error', message: 'bad action 7' },
    { kind: 'crash', message: 'ended with exit code 3' },
    { kind: 'ok', options: [[], []], legal: [true, true], restored: false, branches: [] },
  ];
  const kinds = ['engine-error', 'engine-crash', 'reversal'];
  for (const [index, answer] of failures.entries()) {
    const result = await compareBattle(random, fakeBridge(() => answer), options);
    assert.deepEqual(result.comparatorErrors, []);
    assert.ok(result.decisions.length > 2);
    assert.deepEqual([result.stats.comparedDecisions, result.stats.uncomparedDecisions], [0, result.decisions.length]);
    for (const decision of result.decisions.keys()) {
      assert.ok(result.divergences.some((found) => found.decision === decision && found.kind === kinds[index]));
    }
  }
});

test('the path of the battle does not depend on the engine or on the compared decision', async () => {
  const garbage = fakeBridge(() => ({ kind: 'error', message: 'garbage' }));
  const real = await compareBattle(random, bridge, options);
  for (const other of [await compareBattle(random, garbage, options), await compareBattle(random, bridge, { leafBudget: 2 })]) {
    assert.equal(other.pathDigest, real.pathDigest);
    assert.deepEqual(other.decisions, real.decisions);
  }
  const last = real.decisions.length - 1;
  const single = await compareBattle(random, bridge, { ...options, onlyDecision: last });
  assert.deepEqual(single.divergences, real.divergences.filter(({ decision }) => decision === last));
  assert.deepEqual(await compareBattle(random, bridge, options), real);
});

test('a moved probability is also detected when the decision has an outcome divergence', async () => {
  const input = battleInput([pokemon('Charizard', ['willowisp']), pokemon('Torkoal', ['irondefense'])], [pokemon('Umbreon', ['irondefense'])]);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  const wetter = everyBranch((text) => text.replace('/NONE;-1/', '/SUN;5/'));
  const onlyOutcome = await compareMirror(input, [], decision, wetter);
  assert.deepEqual([...new Set(onlyOutcome.divergences.map(({ kind }) => kind))], ['outcome']);
  const both = await compareMirror(input, [], decision, (answer) => {
    wetter(answer);
    const { branches } = answer;
    const moved = branches[0][0] / 2;
    branches[0][0] -= moved;
    branches[1][0] += moved;
  });
  assert.deepEqual([...new Set(both.divergences.map(({ kind }) => kind))].sort(), ['outcome', 'probability']);
});

test('Showdown accepts every generated decision', () => {
  for (let seed = 0; seed < 5; seed++) {
    const input = { ...random, seed: `${seed},2,3,4` };
    const { battle } = play(input, [], []);
    for (let index = 0; !battle.ended && index < 25; index++) {
      const decision = seededDecision(battle, seedFor(input.seed, index, 'choice'));
      assert.equal(choose(battle, decision), null);
      battle.commitChoices();
    }
  }
});

test('Beat Up: the first hits use the mean of the rolls and the last one the average roll', async () => {
  const input = battleInput(
    [pokemon('Charizard', ['beatup']), pokemon('Torkoal', ['irondefense'])],
    [pokemon('Blissey', ['irondefense']), pokemon('Snorlax', ['irondefense'])],
  );
  const result = await compareBattle({ ...input, decisions: [PREVIEW, ['move 1 1, move 1', quiet]] }, bridge, { ...options, onlyDecision: 1 });
  assert.deepEqual(signaturesOf(result).filter((signature) => !signature.includes('critical hits of a multi-hit move')), []);
});

test('unsupported battles are comparator errors and not divergences', async () => {
  const short = { ...agreed, teams: [agreed.teams[0].slice(0, 3), agreed.teams[1]] as BattleInput['teams'] };
  for (const input of [short, { ...agreed, format: 'gen9ou' }, { ...agreed, decisions: [['team 1234', 'move 1'] as DecisionPair] }]) {
    const result = await compareBattle(input, bridge, options);
    assert.equal(result.comparatorErrors.length, 1);
    assert.deepEqual(result.divergences, []);
  }
});
