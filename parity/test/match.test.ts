import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compareView, nearest, type Outcome, visibleDifferences } from '../src/match.ts';
import { fieldName, type FieldValue, stateFields as parseFields } from '../src/state-text.ts';
import { editPokemon } from './support/mirror-bridge.ts';
import { battleInput, play, pokemon, textOf } from './support/showdown-battle.ts';

const played = (() => {
  const team = [pokemon('Charizard', ['flamethrower', 'irondefense']), pokemon('Torkoal', ['irondefense'])];
  return play(battleInput(team, team), []);
})();
const stateFields = (text: string) => parseFields(text, played.battle.dex);
const fields = stateFields(textOf(played));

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

test('nearest: a branch that also continues goes first and an ended one is still compared by its Pokemon', () => {
  const lost = (value: number) => ['0:0', '0:1', '0:2', '0:3'].map((owner) => hp(owner, value));
  const leaf = outcome(1, hp('1:0', 20));
  const ended = (value: number) => outcome(0.5, ...lost(0), hp('1:0', value));
  assert.equal(nearestIndex(leaf, ended(20), outcome(0.1, ...lost(1), ['0:0', 'item', 'LEFTOVERS'])), 1);
  assert.equal(nearestIndex(leaf, ended(90), ended(20)), 1);
});

test('probability: the tolerance is half a point and the unexplored mass only excuses an excess', () => {
  const leaves = [outcome(0.5), outcome(0.4, hp('0:0', 5))];
  const gaps = (one: number, two: number) => compareView(leaves, [outcome(one), outcome(two, hp('0:0', 5))], 0.1).gaps.length;
  assert.equal(gaps(0.5, 0.5), 0);
  assert.equal(gaps(0.6, 0.4), 0);
  assert.equal(gaps(0.504, 0.396), 0);
  assert.equal(gaps(0.62, 0.38), 2);
});

test('nearest: the probability only decides between equal distances', () => {
  const leaf = outcome(0.1, hp('0:0', 100));
  assert.equal(nearestIndex(leaf, outcome(0.9, hp('0:0', 90)), outcome(0.1, hp('0:0', 99))), 1);
  assert.equal(nearestIndex(leaf, outcome(0.1, hp('0:0', 99)), outcome(0.9, hp('0:0', 101))), 1);
});

test('nearest: a volatile that differs hides its own counter and no other', () => {
  const leaf = outcome(1, ['0:0!', 'volatiles', 'TAUNT'], ['0:0!', 'tauntTurns', 1]);
  const missing = outcome(0.5);
  const otherCounter = outcome(0.5, ['0:0!', 'encoreTurns', 1]);
  assert.equal(nearestIndex(leaf, otherCounter, missing), 1);
  const trapped = outcome(0.5, ['0:0!', 'volatiles', 'PARTIALLYTRAPPED'], ['0:0!', 'partiallytrappedTurns', 4], ['0:0!', 'trapperTurns', 1], ['0:1', 'item', 'A']);
  assert.equal(nearestIndex(outcome(1), outcome(0.5, hp('0:0', 0), ['0:1', 'item', 'A']), trapped), 1);
});

const weakHit = (probability: number, value: number) => outcome(probability, hp('0:0', value));

test('a wrong value in every branch does not hide a moved probability', () => {
  const leaves = [weakHit(0.8, 60), weakHit(0.2, 100)];
  const compared = (hit: number) => compareView(leaves, [weakHit(hit, 59), weakHit(1 - hit, 99)], 0);
  assert.deepEqual([compared(0.8).gaps.length, compared(0.8).conclusive, compared(0.8).pairs.length], [0, true, 2]);
  assert.deepEqual([compared(0.5).gaps.length, compared(0.5).conclusive, compared(0.5).pairs.length], [2, true, 2]);
});

test('an ambiguous pairing is not conclusive', () => {
  const leaves = [weakHit(0.5, 60), weakHit(0.5, 62)];
  const { gaps, conclusive } = compareView(leaves, [weakHit(0.3, 59), weakHit(0.7, 61)], 0);
  assert.deepEqual([gaps.length, conclusive], [0, false]);
});

test('after the end of the battle only the Pokemon are compared', () => {
  const over = ['0:0', '0:1', '0:2', '0:3'];
  const ended = (text: string) => over.reduce((value, _, index) => editPokemon(value, 0, index, { 6: '0' }), text);
  const text = textOf(play(battleInput([pokemon('Charizard', ['irondefense'])], [pokemon('Torkoal', ['irondefense'])]), []));
  const changed = text.replace('/NONE;-1/', '/SUN;5/');
  assert.notDeepEqual(stateFields(changed), stateFields(text));
  assert.deepEqual(stateFields(ended(changed)), stateFields(ended(text)));
  assert.notDeepEqual(stateFields(ended(editPokemon(text, 1, 0, { 6: '1' }))), stateFields(ended(text)));
});
