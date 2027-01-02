import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, afterEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { startBridge } from '../src/bridge.ts';
import { choose, seededDecision, seedFor } from '../src/choices.ts';
import { compareBattle, DEFAULT_LEAF_BUDGET, type LeafValue } from '../src/compare.ts';
import type { BattleInput, DecisionPair, DivergenceKind, EngineAnswer, EngineBridge } from '../src/types.ts';
import { type Alteration, compareMirror, editPokemon, everyBranch, fakeBridge, signaturesOf } from './support/mirror-bridge.ts';
import { battleInput, branchesOf, play, pokemon, PREVIEW, textOf } from './support/showdown-battle.ts';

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
    { kind: 'error', message: 'action one: slot 0 cannot mega evolve' },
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

test('a comparator error names the decision accepted by reproduce', async () => {
  const member = (species: string, ability: string, move = 'Protect') => pokemon(species, [move], { ability, nature: 'Hardy' });
  const teams = [
    [member('Charizard', 'Blaze', 'Flamethrower'), member('Snorlax', 'Thick Fat'), member('Garchomp', 'Rough Skin'),
      member('Arcanine', 'Intimidate'), member('Gardevoir', 'Synchronize'), member('Tyranitar', 'Sand Stream')],
    [member('Umbreon', 'Inner Focus'), member('Milotic', 'Marvel Scale'), member('Incineroar', 'Intimidate'),
      member('Lucario', 'Inner Focus'), member('Blastoise', 'Rain Dish'), member('Sylveon', 'Pixilate')],
  ] as BattleInput['teams'];
  const input = battleInput([], [], {
    id: 'invalid-choice',
    teams,
    maxTurns: 1,
    decisions: [PREVIEW, ['move 1, move 1', quiet]],
  });
  const result = await compareBattle(input, bridge, options);
  assert.equal(result.decisions.length, 1);
  assert.deepEqual(result.comparatorErrors, ["invalid-choice#1: player 1: Can't move: Flamethrower needs a target"]);

  const directory = mkdtempSync(join(tmpdir(), 'parity-case-'));
  try {
    const file = join(directory, 'battles.json');
    writeFileSync(file, JSON.stringify({ schemaVersion: 1, battles: [input] }));
    const name = result.comparatorErrors[0].split(':')[0];
    const reproduced = spawnSync(process.execPath, [
      fileURLToPath(new URL('../src/cli.ts', import.meta.url)), 'reproduce', '--battles', file, '--case', name, '--bridge', executable,
    ], { encoding: 'utf8' });
    assert.equal(reproduced.status, 2, reproduced.stderr);
    const { comparatorErrors, decision } = JSON.parse(reproduced.stdout);
    assert.equal(decision, 1);
    assert.deepEqual(comparatorErrors, result.comparatorErrors);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test('a comparator error identifies the battle or the decision that started', async () => {
  const startupError = await compareBattle({ ...agreed, format: 'missing' }, bridge, options);
  assert.deepEqual(startupError.comparatorErrors, [`${agreed.id}: unsupported format: missing`]);

  const lateError = await compareBattle(agreed, bridge, {
    ...options,
    get onlyDecision(): number {
      throw new Error('decision was added');
    },
  });
  assert.equal(lateError.decisions.length, 1);
  assert.deepEqual(lateError.comparatorErrors, [`${agreed.id}#0: decision was added`]);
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

const hitPoints = (amount: number) => everyBranch((text) => editPokemon(text, 1, 0, { 6: (value) => String(Number(value) + amount) }));

test('a wrong damage in every branch does not hide a wrong accuracy', async () => {
  const input = battleInput([pokemon('Charizard', ['hydropump']), pokemon('Torkoal', ['irondefense'])], [pokemon('Umbreon', ['irondefense'])]);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  const lessAccurate: Alteration = (answer) => {
    const { hp } = play(input, []).battle.sides[1].active[0];
    const missed = ([, text]: [number, string]) => Number(text.split('/')[1].split(',')[6]) === hp;
    for (const branch of answer.branches) branch[0] *= missed(branch) ? 50 / 20 : 50 / 80;
    hitPoints(-1)(answer);
    answer.branches = answer.branches.flatMap(([chance, text]): [number, string][] => [[chance / 2, text], [chance / 2, text]]);
  };
  assert.deepEqual(signaturesOf(await compareMirror(input, [], decision, lessAccurate)).filter((name) => name.startsWith('probability')), ['probability: accuracy of Hydro Pump']);
  assert.deepEqual((await compareMirror(input, [], decision, lessAccurate)).inconclusiveDecisions, []);
  const onlyDamage = await compareMirror(input, [], decision, hitPoints(-1));
  assert.ok(signaturesOf(onlyDamage).every((name) => name.startsWith('outcome')));
});

test('a critical branch of the engine is detected when Showdown has no critical hit', async () => {
  const input = battleInput(
    [pokemon('Charizard', ['aerialace']), pokemon('Torkoal', ['irondefense'])],
    [pokemon('Umbreon', ['irondefense'], { ability: 'Shell Armor' })],
  );
  const extra: Alteration = ({ branches }) => {
    if (branches.length > 1) return;
    const [[, text]] = branches;
    branches[0][0] = 95;
    branches.push([5, editPokemon(text, 1, 0, { 6: (value) => String(Number(value) - 10) })]);
  };
  let asked = 0;
  const result = await compareMirror(input, [], ['move 1 1, move 1', quiet], (answer) => {
    if (asked++) extra(answer);
  });
  assert.equal(asked, 2);
  assert.deepEqual(signaturesOf(result), ['probability: only in the engine: Aerial Ace: hp']);
});

test('damage that only the engine gives to an immune target is detected in the full view', async () => {
  const input = battleInput([pokemon('Charizard', ['tackle']), pokemon('Torkoal', ['irondefense'])], [pokemon('Gengar', ['irondefense'])]);
  let asked = 0;
  const result = await compareMirror(input, [], ['move 1 1, move 1', quiet], (answer) => {
    if (asked++) hitPoints(-10)(answer);
  });
  assert.equal(asked, 2);
  assert.deepEqual(result.divergences.map(({ kind }) => kind), ['outcome']);
});

test('an attack that is only used in an unexplored leaf is checked in the full view', async () => {
  const input = battleInput([pokemon('Charizard', ['aerialace']), pokemon('Torkoal', ['irondefense'])], [pokemon('Umbreon', ['spore', 'irondefense'])]);
  const asked: boolean[] = [];
  const engine = fakeBridge((branchOnDamage) => {
    asked.push(branchOnDamage);
    return { kind: 'ok', options: [[], []], legal: [true, true], restored: true, branches: [[100, textOf(play(input, []))]] };
  });
  const asleep: DecisionPair = ['move 1 1, move 1', 'move 2, move 1'];
  const decisions: DecisionPair[] = [PREVIEW, ['move 1 1, move 1', 'move 1 1, move 1'], asleep, asleep];
  await compareBattle({ ...input, decisions }, engine, { leafBudget: 1, onlyDecision: 3 });
  assert.deepEqual(asked, [false, true]);
});

const rolledDamages = (input: BattleInput, before: DecisionPair[], decision: DecisionPair, left: (battle: any) => number): number[] =>
  Array.from({ length: 16 }, (_, index) => {
    const { battle } = play(input, before);
    const start = left(battle);
    battle.randomizer = (damage: number) => battle.trunc(battle.trunc(damage * (100 - index)) / 100);
    choose(battle, decision);
    battle.commitChoices();
    return start - left(battle);
  });

const shareOf = ({ leaves }: ReturnType<typeof branchesOf>, line: string): number => {
  const share = (chosen: typeof leaves) => chosen.reduce((sum, { full }) => sum + full, 0);
  return share(leaves.filter(({ value }) => value.log.some((entry) => entry.startsWith(line)))) / share(leaves);
};

test('a target faints in the full view when the 16 damages of Showdown are enough', () => {
  const input = battleInput([pokemon('Charizard', ['aerialace'], { level: 30 })], [pokemon('Aggron', ['irondefense'], { ability: 'Shell Armor' })]);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  const damages = rolledDamages(input, [], decision, (battle) => battle.sides[1].active[0].hp);
  const start = play(input, []);
  start.battle.sides[1].active[0].hp = Math.min(...damages);
  assert.ok(Math.trunc(Math.max(...damages) * 0.925) < Math.min(...damages));
  assert.equal(shareOf(branchesOf(start, decision), '|faint|p2a'), 1);
});

test('the chance to break a Substitute by roll uses its own HP', () => {
  const input = battleInput(
    [pokemon('Charizard', ['aerialace', 'irondefense'])],
    [pokemon('Umbreon', ['substitute', 'irondefense', 'protect'], { ability: 'Shell Armor' })],
  );
  const before: DecisionPair[] = [['move 2, move 1', quiet]];
  const decision: DecisionPair = ['move 1 1, move 1', 'move 2, move 1'];
  const start = play(input, before);
  const [target] = start.battle.sides[1].active;
  const damages = rolledDamages(input, [['move 2, move 1', 'move 3, move 1']], decision, (battle) => battle.sides[1].active[0].hp);
  const middle = damages.slice().sort((a, b) => a - b)[8];
  target.volatiles.substitute.hp = middle;
  target.hp = middle - 1;
  assert.ok(Math.abs(shareOf(branchesOf(start, decision), '|-end|p2a: Umbreon|Substitute') - damages.filter((damage) => damage >= middle).length / 16) < 1e-9);
});

test('the chance to faint by roll counts the 16 damages of Showdown', () => {
  const input = battleInput([pokemon('Charizard', ['aerialace'], { level: 20 })], [pokemon('Umbreon', ['irondefense'], { ability: 'Shell Armor' })]);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  const start = play(input, []);
  const [target] = start.battle.sides[1].active;
  const damages = rolledDamages(input, [], decision, (battle) => battle.sides[1].active[0].hp);
  const highest = Math.max(...damages);
  assert.notEqual(damages.filter((damage) => damage >= highest - 1).length, damages.filter((_, index) => Math.trunc((highest * (100 - index)) / 100) >= highest - 1).length);
  for (let hp = Math.min(...damages); hp <= highest; hp++) {
    target.hp = hp;
    const fainting = shareOf(branchesOf(start, decision), '|faint|p2a');
    assert.ok(Math.abs(fainting - damages.filter((damage) => damage >= hp).length / 16) < 1e-9, `${hp}: ${fainting}`);
  }
});

test('a roll that makes one target faint does not stop the check of the other hits', async () => {
  const input = battleInput(
    [pokemon('Charizard', ['aerialace']), pokemon('Torkoal', ['tackle'])],
    [pokemon('Umbreon', ['irondefense']), pokemon('Alakazam', ['irondefense'], { level: 25 })],
  );
  const decision: DecisionPair = ['move 1 1, move 1 2', quiet];
  const damaged = play(input, []);
  const target = damaged.battle.sides[1].active[1];
  const rolls = (hp: number) => {
    target.hp = hp;
    return branchesOf(damaged, decision).leaves;
  };
  const hits = rolls(target.maxhp).flatMap(({ value }) => value.hits).filter(({ move, critical }) => move === 'tackle' && !critical);
  const { highest } = hits[0];
  const isCritical = (name: string) => ({ value }: { value: LeafValue }) => value.hits.some(({ move, critical }) => move === name && critical);
  const leaves = rolls(highest).filter((leaf) => leaf.full > 0 && !isCritical('tackle')(leaf));
  assert.equal(leaves.length, 4);
  for (const critical of [true, false]) {
    const [first, second] = leaves.filter((leaf) => isCritical('aerialace')(leaf) === critical).map(({ full }) => full);
    assert.ok(Math.abs(Math.min(first, second) / (first + second) - 1 / 16) < 1e-9);
  }
});

test('a state that the engine cannot represent takes the blame of every divergence of the decision', async () => {
  const compare = (move: string, target = '', alter: Alteration = hitPoints(-1)) =>
    compareMirror(
      battleInput([pokemon('Charizard', [move, 'aerialace']), pokemon('Torkoal', ['irondefense'])], [pokemon('Umbreon', ['irondefense'])]),
      [[`move 1${target}, move 1`, quiet]],
      ['move 2 1, move 1', quiet],
      alter,
    );
  assert.deepEqual(signaturesOf(await compare('wonderroom')), ['engine-error: state: Wonder Room is not represented']);
  assert.deepEqual(signaturesOf(await compare('fairylock')), ['engine-error: state: Fairy Lock is not represented']);
  assert.deepEqual(signaturesOf(await compare('trickortreat', ' 1')), ['engine-error: state: added type is not represented']);
  for (const answer of [
    { kind: 'panic', message: 'index 1 out of 0 @ src/a.rs:1' },
    { kind: 'error', message: 'state: invalid poke_engine::engine::abilities::Abilities: BLAZE' },
  ] satisfies EngineAnswer[]) {
    const kept = signaturesOf(await compare('gravity', '', () => answer));
    assert.deepEqual([kept.length, kept[0].includes('Gravity')], [1, false]);
  }
  assert.match(signaturesOf(await compare('gravity', '', () => ({ kind: 'error', message: 'state: missing field 12' })))[0], /^comparator error/);
  const { divergences, stats } = await compare('gravity');
  assert.deepEqual(divergences.map(({ kind, detail }) => [kind, (detail as { instead: string[] }).instead]), [['engine-error', ['outcome: Aerial Ace: hp']]]);
  assert.deepEqual([stats.comparedDecisions, stats.uncomparedDecisions], [0, 1]);
});

test('a request that the comparator writes wrongly is a comparator error and a gap of the engine is not', async () => {
  const answer = (message: string) => compareAgreed(fakeBridge(() => ({ kind: 'error', message })));
  const invalid = (table: string, name: string) => `state: invalid poke_engine::engine::${table}: ${name}`;
  for (const message of [invalid('items::Items', 'CHARIZARDITEZ'), 'state: invalid digit found in string', 'state: missing field 12', 'action one: missing move', 'request: missing state']) {
    const { divergences, comparatorErrors } = await answer(message);
    assert.deepEqual([divergences.length, comparatorErrors.length], [0, 1], message);
  }
  for (const [message, signature] of [
    [invalid('items::Items', 'CHARIZARDITEY'), `engine-error: ${invalid('items::Items', 'CHARIZARDITEY')}`],
    ['action two: slot 1 cannot mega evolve', 'engine-error: action: slot N cannot mega evolve'],
  ]) {
    const result = await answer(message);
    assert.deepEqual(signaturesOf(result), [signature]);
  }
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
