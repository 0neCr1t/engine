import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { choose, seededDecision, seedFor } from '../src/choices.ts';
import type { LeafValue } from '../src/compare.ts';
import type { Enumeration } from '../src/enumerate.ts';
import type { BattlesFile, DecisionPair, PokemonSet } from '../src/types.ts';
import { battleInput, branchesOf, chanceOf, play, pokemon } from './support/showdown-battle.ts';

const BUDGET = 500;
const SUITE_BATTLES = 4;
const SUITE_DECISIONS = 12;
const SUITE_BUDGET = 200;
const ERROR = 1e-9;
const partner = pokemon('Snorlax', ['irondefense', 'protect', 'bodyslam']);
const wall = pokemon('Umbreon', ['irondefense', 'protect']);
const quiet = 'move 1, move 1';

function outcomes({ leaves }: Enumeration<LeafValue>): Map<string, [number, number]> {
  const found = new Map<string, [number, number]>();
  for (const { value, full, average } of leaves) {
    const [knownFull, knownAverage] = found.get(value.text) ?? [0, 0];
    found.set(value.text, [knownFull + full, knownAverage + average]);
  }
  return found;
}

interface Scenario {
  one: PokemonSet[];
  two: PokemonSet[];
  before?: DecisionPair[];
  decision: DecisionPair;
  complete: boolean;
}

const slow = pokemon('Torkoal', ['irondefense', 'protect']);
const twin = (moves: string[], item = '') => pokemon('Charizard', moves, { item });
const scenarios: Record<string, Scenario> = {
  'residual events of equal Speed': {
    one: [twin(['irondefense', 'willowisp'], 'Leftovers'), partner],
    two: [twin(['irondefense', 'willowisp'], 'Leftovers'), slow],
    decision: ['move 1, move 1', quiet],
    complete: false,
  },
  'moves of equal Speed that depend on the order': {
    one: [twin(['aerialace'], 'Focus Sash'), partner],
    two: [twin(['aerialace'], 'Focus Sash'), slow],
    decision: ['move 1 1, move 1', 'move 1 1, move 1'],
    complete: false,
  },
  'switches of equal Speed with abilities on entry': {
    one: [wall, partner, pokemon('Gyarados', ['irondefense'], { ability: 'Intimidate' })],
    two: [pokemon('Skarmory', ['irondefense']), slow, pokemon('Gyarados', ['irondefense'], { ability: 'Intimidate' })],
    decision: ['switch 3, move 1', 'switch 3, move 1'],
    complete: false,
  },
  'a spread move with a secondary effect': {
    one: [twin(['rockslide']), partner],
    two: [wall, slow],
    decision: ['move 1, move 1', quiet],
    complete: true,
  },
  'a random target': {
    one: [twin(['outrage']), partner],
    two: [wall, slow],
    decision: ['move 1, move 1', quiet],
    complete: true,
  },
  'sleep and confusion in progress': {
    one: [twin(['spore', 'confuseray', 'irondefense']), partner],
    two: [wall, slow],
    before: [['move 1 1, move 1', quiet], ['move 2 2, move 1', quiet]],
    decision: ['move 3, move 1', quiet],
    complete: true,
  },
  'a tie behind a move whose user has fainted': {
    one: [pokemon('Ninjask', ['xscissor']), twin(['aerialace'])],
    two: [pokemon('Alakazam', ['aerialace']), twin(['aerialace'])],
    decision: ['move 1 1, move 1 2', 'move 1 1, move 1 2'],
    complete: false,
  },
};

function assertSameOutcomes(full: Enumeration<LeafValue>, collapsed: Enumeration<LeafValue>): void {
  assert.ok(collapsed.unexploredFull < ERROR, `${collapsed.leaves.length} leaves leave ${collapsed.unexploredFull}`);
  const [expected, actual] = [outcomes(full), outcomes(collapsed)];
  if (full.unexploredFull < ERROR) assert.equal(actual.size, expected.size);
  for (const [text, masses] of expected) {
    const found = actual.get(text);
    assert.ok(found, 'the collapsed tree does not have an outcome of the full tree');
    const missing = [full.unexploredFull, full.unexploredAverage];
    masses.forEach((mass, view) => {
      assert.ok(found[view] > mass - ERROR && found[view] < mass + missing[view] + ERROR, `${found[view]} is not ${mass}`);
    });
  }
}

for (const [name, { one, two, before = [], decision, complete }] of Object.entries(scenarios)) {
  test(`the collapsed tree gives the same outcomes as the full tree: ${name}`, () => {
    const start = play(battleInput(one, two), before);
    const full = branchesOf(start, decision, BUDGET, { collapse: false });
    assert.equal(full.unexploredFull < ERROR, complete);
    const collapsed = branchesOf(start, decision, BUDGET);
    assert.ok(collapsed.leaves.length <= full.leaves.length);
    assertSameOutcomes(full, collapsed);
  });
}

test('the collapsed tree gives the same outcomes as the full tree in decisions of the suite', { timeout: 120_000 }, () => {
  const { battles }: BattlesFile = JSON.parse(readFileSync(new URL('../suites/pr.json', import.meta.url), 'utf8'));
  let complete = 0;
  for (const input of battles.slice(0, SUITE_BATTLES)) {
    const played = play(input, [], []);
    for (let index = 0; !played.battle.ended && index < SUITE_DECISIONS; index++) {
      const decision = seededDecision(played.battle, seedFor(input.seed, index, 'choice'));
      const full = branchesOf(played, decision, SUITE_BUDGET, { collapse: false });
      if (full.unexploredFull < ERROR) {
        assertSameOutcomes(full, branchesOf(played, decision, SUITE_BUDGET));
        complete++;
      }
      choose(played.battle, decision);
      played.battle.commitChoices();
    }
  }
  assert.ok(complete > 0);
});

test('a random target that a spread move does not use has no branches in the collapsed tree', () => {
  const start = play(battleInput([twin(['earthquake']), partner], [pokemon('Skarmory', ['irondefense']), pokemon('Gyarados', ['irondefense'])]), []);
  const sizes = [false, true].map((collapse) => branchesOf(start, ['move 1, move 1', quiet], BUDGET, { collapse }).leaves.length);
  assert.deepEqual(sizes, [32, 2]);
});

test('Dragon Darts rolls for each of its targets', () => {
  const two = [pokemon('Umbreon', ['irondefense']), pokemon('Snorlax', ['irondefense'])];
  const played = play(battleInput([pokemon('Dragapult', ['dragondarts']), partner], two), []);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  const target = played.battle.sides[1].active[1];
  const { highest } = branchesOf(played, decision, BUDGET).leaves.flatMap(({ value }) => value.hits).find((hit) => hit.target === '1:1' && !hit.critical)!;
  target.hp = highest;
  const faints = ({ value }: { value: LeafValue }) => value.hits.every(({ critical }) => !critical) && value.log.some((line) => line.startsWith('|faint|p2b'));
  const regular = branchesOf(played, decision, BUDGET).leaves.filter(({ full, value }) => full > 0 && value.hits.every(({ critical }) => !critical));
  const total = regular.reduce((sum, { full }) => sum + full, 0);
  const fainting = regular.filter(faints).reduce((sum, { full }) => sum + full, 0);
  assert.ok(Math.abs(fainting / total - 1 / 16) < ERROR, `${fainting / total}`);
});

test('a tie behind a move whose user has fainted is resolved in both orders', () => {
  const { one, two, decision } = scenarios['a tie behind a move whose user has fainted'];
  const tree = branchesOf(play(battleInput(one, two), []), decision, BUDGET);
  const first = (side: string) => (log: string[]) => log.find((line) => /^\|move\|p.b: Charizard/.test(line))!.startsWith(`|move|${side}b`);
  for (const side of ['p1', 'p2']) assert.ok(Math.abs(chanceOf(tree, first(side)) - 0.5) < ERROR);
});
