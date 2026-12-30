import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compareView, type Mask, nearest, type Outcome, visibleDifferences } from '../src/match.ts';
import { fieldName, type FieldValue, stateFields } from '../src/state-text.ts';
import { battleInput, play, pokemon, textOf } from './support/showdown-battle.ts';

const { fields } = (() => {
  const team = [pokemon('Charizard', ['flamethrower', 'irondefense']), pokemon('Torkoal', ['irondefense'])];
  return { fields: stateFields(textOf(play(battleInput(team, team), []))) };
})();

type Change = [owner: string, name: string, value: FieldValue];

function outcome(probability: number, ...changes: Change[]): Outcome {
  const values = fields.slice();
  for (const [owner, name, value] of changes) {
    const found = values.flatMap((_, index) => (fieldName(index).owner === owner && fieldName(index).name === name ? [index] : []));
    assert.ok(found.length > 0, `${owner} ${name}`);
    for (const index of found) values[index] = value;
  }
  return { fields: values, probability };
}

const hp = (owner: string, value: number): Change => [owner, 'hp', value];
const nearestIndex = (leaf: Outcome, ...branches: Outcome[]) => nearest(leaf, branches)!.index;

test('nearest: the lock of the moves and the counters of a volatile count once', () => {
  const leaf = outcome(1, ['0:0!', 'volatiles', 'LOCKEDMOVE'], ['0:0!', 'lockedmoveTurns', 1], ['0:0', 'moveLock', 'true']);
  const sameVolatile = outcome(0.5, ['0:0!', 'volatiles', 'LOCKEDMOVE'], ['0:0!', 'lockedmoveTurns', 1]);
  const other = outcome(0.5, ['0:0!', 'volatiles', ''], ['0:0', 'moveLock', 'true']);
  assert.equal(nearestIndex(leaf, other, sameVolatile), 1);
});

test('nearest: another active Pokemon is farther than a few different values of the same one', () => {
  const leaf = outcome(1, ['0:0!', 'active', '1']);
  const samePokemon = outcome(0.5, ['0:0!', 'active', '1'], ['0:0!', 'boost spe', 1], ['0:0', 'item', 'LEFTOVERS']);
  assert.equal(nearestIndex(leaf, outcome(0.5, ['0:0!', 'active', '2']), samePokemon), 1);
});

test('nearest: a faint counts once and equal scores are decided by the hit points', () => {
  const fainted = outcome(0.5, hp('0:0', 0), ['0:0', 'species', ''], ['0:0', 'ability', ''], ['0:0', 'stats', '']);
  assert.equal(nearestIndex(outcome(1), outcome(0.5, ['0:1', 'item', 'A'], ['0:2', 'item', 'A'], ['0:3', 'item', 'A']), fainted), 1);
  assert.equal(nearestIndex(outcome(1, hp('0:0', 147)), outcome(0.9, hp('0:0', 113)), outcome(0.1, hp('0:0', 152))), 1);
});

test('a battle that ends on one side only is compared by its survivors', () => {
  const over = outcome(1, ...['0:0', '0:1', '0:2', '0:3'].map((owner) => hp(owner, 0)), ['1:0', 'item', 'LEFTOVERS'], hp('1:0', 5));
  assert.deepEqual(visibleDifferences(over, outcome(1)).map(({ owner, name }) => `${owner} ${name}`), ['0:0 hp', '0:1 hp', '0:2 hp', '0:3 hp']);
});

test('probability: the tolerance is half a point and the unexplored mass only excuses an excess', () => {
  const leaves = [outcome(0.5), outcome(0.4, hp('0:0', 5))];
  const gaps = (one: number, two: number) => compareView(leaves, [outcome(one), outcome(two, hp('0:0', 5))], 0.1).gaps.length;
  assert.equal(gaps(0.5, 0.5), 0);
  assert.equal(gaps(0.6, 0.4), 0);
  assert.equal(gaps(0.504, 0.396), 0);
  assert.equal(gaps(0.62, 0.38), 2);
});

test('probability after an outcome: an unmatched leaf keeps the mass of its nearest branch', () => {
  const leaves = [outcome(0.5, hp('0:0', 100)), outcome(0.5, hp('0:0', 50), ['0:0', 'item', 'LEFTOVERS'])];
  const branches = [outcome(0.5, hp('0:0', 100)), outcome(0.5, hp('0:0', 51), ['0:0', 'item', 'LEFTOVERS'], ['0:0', 'status', 'BURN'])];
  assert.deepEqual(compareView(leaves, branches, 0).unmatched, [1]);
  const near = nearest(leaves[1], branches)!;
  assert.equal(near.index, 1);
  const hitPoints: Mask = { fields: new Set(near.differences.filter(({ name }) => name === 'hp').map(({ index }) => index)), pairs: new Map() };
  assert.deepEqual(compareView(leaves, branches, 0, hitPoints).unmatched, [1]);
  assert.deepEqual(compareView(leaves, branches, 0, { ...hitPoints, pairs: new Map([[1, 1]]) }).gaps, []);
});
