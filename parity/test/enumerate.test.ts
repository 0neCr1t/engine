import assert from 'node:assert/strict';
import { test } from 'node:test';
import { enumerate } from '../src/enumerate.ts';
import { battleInput, branchesOf, chanceOf, play, pokemon } from './support/showdown-battle.ts';
import type { DecisionPair } from '../src/types.ts';

const close = (actual: number, expected: number) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} is not ${expected}`);
const says = (text: string) => (log: string[]) => log.some((line) => line.includes(text));

const attacker = pokemon('Charizard', ['scald', 'willowisp', 'flamethrower', 'irondefense']);
const wall = pokemon('Umbreon', ['irondefense', 'protect']);
const partner = pokemon('Snorlax', ['irondefense', 'protect']);
const quiet = 'move 1, move 1';

test('the explored leaves and the unexplored mass add up to one with every budget', () => {
  const start = play(battleInput([attacker, partner], [wall, partner]), []);
  const decision: DecisionPair = ['move 1 1, move 1', quiet];
  for (const budget of [1, 2, 3, 5, 5000]) {
    const { leaves, unexploredFull, unexploredAverage } = branchesOf(start, decision, budget);
    close(leaves.reduce((sum, leaf) => sum + leaf.full, unexploredFull), 1);
    close(leaves.reduce((sum, leaf) => sum + leaf.average, unexploredAverage), 1);
    assert.ok(leaves.length <= budget);
  }
});

test('the most probable branches are explored first', () => {
  const result = enumerate((random) => [random.randomChance(1, 10), random.randomChance(1, 4)].join(), 2);
  assert.deepEqual(result.leaves.map(({ value }) => value), ['false,false', 'false,true']);
  close(result.unexploredFull, 1 - 0.9);
});

test('a random call without a known collapse is refused', () => {
  assert.throws(() => enumerate((random) => random.random(100), 10), /unsupported random call: random\(0, 100\)/);
  assert.throws(() => enumerate((random) => random.random(), 10), /unsupported random call: random\(\)/);
});

test('accuracy: a move with 85 % misses 15 % of the time', () => {
  const result = branchesOf(play(battleInput([attacker, partner], [wall, partner]), []), ['move 2 1, move 1', quiet]);
  close(chanceOf(result, says('|-status|p2a: Umbreon|brn')), 0.85);
  close(chanceOf(result, says('[miss]')), 0.15);
});

test('critical hit: 1/24 in the full view and never in the average view', () => {
  const start = play(battleInput([pokemon('Charizard', ['aerialace']), partner], [wall, partner]), []);
  const result = branchesOf(start, ['move 1 1, move 1', quiet]);
  close(chanceOf(result, says('|-crit|')), 1 / 24);
  close(chanceOf(result, says('|-crit|'), 'average'), 0);
  close(chanceOf(result, () => true, 'average'), 1);
});

test('secondary effect: 30 % burn', () => {
  const result = branchesOf(play(battleInput([attacker, partner], [wall, partner]), []), ['move 1 1, move 1', quiet]);
  close(chanceOf(result, says('|-status|p2a: Umbreon|brn'), 'average'), 0.3);
});

test('full paralysis: 1/8', () => {
  const input = battleInput([pokemon('Charizard', ['nuzzle']), partner], [wall, partner]);
  const result = branchesOf(play(input, [['move 1 1, move 1', quiet]]), ['move 1 1, move 1', quiet]);
  close(chanceOf(result, says('|cant|p2a: Umbreon|par'), 'average'), 1 / 8);
});

test('sleep: the hidden counter becomes the conditional chance of waking up', () => {
  const sleeper = pokemon('Charizard', ['spore', 'irondefense']);
  const calm: DecisionPair = ['move 2, move 1', quiet];
  const wakes = says('|-curestatus|p2a: Umbreon|slp');
  const secondTurn = play(battleInput([sleeper, partner], [wall, partner]), [['move 1 1, move 1', quiet]]);
  close(chanceOf(branchesOf(secondTurn, calm), wakes), 1 / 3);

  const stillAsleep = Array.from({ length: 20 }, (_, index) =>
    play(battleInput([sleeper, partner], [wall, partner], { seed: `${index},2,3,4` }), [['move 1 1, move 1', quiet], calm]),
  ).filter(({ battle }) => battle.sides[1].active[0].status === 'slp');
  assert.ok(stillAsleep.length > 0);
  for (const start of stillAsleep) close(chanceOf(branchesOf(start, calm), wakes), 1);
});

test('a Speed tie between two moves is resolved in both orders', () => {
  const glass = pokemon('Charizard', ['closecombat', 'irondefense'], { item: 'Focus Sash' });
  const start = play(battleInput([glass, partner], [glass, wall]), []);
  const result = branchesOf(start, ['move 1 1, move 1', 'move 1 1, move 1']);
  const firstMove = (side: string) => (log: string[]) => log.find((line) => line.startsWith('|move|p') && line.includes('Charizard|'))!.startsWith(`|move|${side}a`);
  close(chanceOf(result, firstMove('p1')), 0.5);
  close(chanceOf(result, firstMove('p2')), 0.5);
});
