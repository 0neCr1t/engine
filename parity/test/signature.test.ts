import assert from 'node:assert/strict';
import { test } from 'node:test';
import { failureSignature, optionsSignatures } from '../src/signature.ts';
import type { DecisionPair, PokemonSet } from '../src/types.ts';
import { type Alteration, compareMirror, editPokemon, everyBranch, signaturesOf } from './support/mirror-bridge.ts';
import { battleInput, pokemon, slotField } from './support/showdown-battle.ts';

const HP = 6;
const ABILITY = 8;
const WEIGHT = 21;
const FIRST_MOVE = 22;
const DURATIONS = 2;
const quiet = 'move 1, move 1';
const partner = pokemon('Torkoal', ['irondefense', 'protect']);
const wall = pokemon('Umbreon', ['irondefense', 'protect', 'willowisp', 'taunt', 'confuseray', 'rest']);

interface Case {
  one?: PokemonSet;
  two?: PokemonSet;
  before?: DecisionPair[];
  decision?: DecisionPair;
  alter: Alteration;
}

const lead = (moves: string[], changes: Partial<PokemonSet> = {}) => pokemon('Charizard', moves, changes);
const added = (amount: number) => (value: string) => String(Number(value) + amount);
const usedPoint = (value: string) => value.replace(/\d+$/, (points) => String(Number(points) - 1));
const signaturesFor = async ({ one = lead(['irondefense']), two = wall, before = [], decision = [quiet, quiet], alter }: Case) =>
  signaturesOf(await compareMirror(battleInput([one, partner], [two, partner]), before, decision, alter));

const hitPoints = (side: number, index: number, amount: number) => everyBranch((text) => editPokemon(text, side, index, { [HP]: added(amount) }));
const volatiles = (change: (value: string) => string) => (text: string) => {
  const parts = text.split('/');
  const fields = parts[0].split('=');
  fields[8] = change(fields[8]);
  parts[0] = fields.join('=');
  return parts.join('/');
};
const durations = (index: number, value: string) => (text: string) => {
  const current = slotField(text, 0, 0, DURATIONS);
  return text.replace(current, current.split(';').with(index, value).join(';'));
};

test('an identical engine has no divergences', async () => {
  assert.deepEqual(await signaturesFor({ one: lead(['scald']), decision: ['move 1 1, move 1', quiet], alter: () => {} }), []);
});

test('the signature names the cause and does not change with the species or the numbers', async () => {
  for (const species of ['Charizard', 'Garchomp']) {
    const one = pokemon(species, ['aerialace'], { item: 'Life Orb' });
    for (const amount of [1, -1]) {
      assert.deepEqual(await signaturesFor({ one, decision: ['move 1 1, move 1', quiet], alter: hitPoints(0, 0, amount) }), ['outcome: Life Orb: hp']);
    }
  }
});

test('damage that differs by the modifier of an effect is named after the effect', async () => {
  const one = lead(['aerialace'], { item: 'Sharp Beak' });
  const two = pokemon('Blissey', ['irondefense']);
  const alter = everyBranch((text) => editPokemon(text, 1, 0, { [HP]: (value) => String(Math.round(330 - (330 - Number(value)) / 1.2)) }));
  assert.deepEqual(await signaturesFor({ one, two, decision: ['move 1 1, move 1', quiet], alter }), ['outcome: Sharp Beak: hp']);
});

test('survival at one hit point is named after the effect that keeps it', async () => {
  const two = pokemon('Alakazam', ['irondefense'], { item: 'Focus Sash', level: 5 });
  assert.deepEqual(await signaturesFor({ one: lead(['closecombat']), two, decision: ['move 1 1, move 1', quiet], alter: hitPoints(1, 0, 1) }), ['outcome: Focus Sash: hp']);
});

test('Mega Evolution: one signature for the weight and one per species for the rest', async () => {
  const one = lead(['irondefense'], { item: 'Charizardite Y' });
  const decision: DecisionPair = ['move 1 mega, move 1', quiet];
  const change = (field: number, value: string) => everyBranch((text) => editPokemon(text, 0, 0, { [field]: value }));
  assert.deepEqual(await signaturesFor({ one, decision, alter: change(WEIGHT, '1') }), ['outcome: Mega Evolution: weight']);
  assert.deepEqual(await signaturesFor({ one, decision, alter: change(ABILITY, 'BLAZE') }), ['outcome: Mega Evolution of Charizard: ability']);
});

test('Taunt: one signature for its turns and different ones for a missing and an extra effect', async () => {
  const taunted: DecisionPair = [quiet, 'move 4 1, move 1'];
  const one = lead(['aerialace', 'irondefense']);
  const attack = 'move 1 1, move 1';
  const cases = { one, decision: [attack, taunted[1]] as DecisionPair };
  const later = { one, before: [cases.decision], decision: [attack, quiet] as DecisionPair };
  assert.deepEqual(await signaturesFor({ ...cases, alter: everyBranch(durations(4, '3')) }), ['outcome: taunt: TAUNT turns']);
  assert.deepEqual(await signaturesFor({ ...later, alter: everyBranch(durations(4, '3')) }), ['outcome: taunt: TAUNT turns']);
  assert.deepEqual(await signaturesFor({ ...later, alter: everyBranch(volatiles((value) => value.replace('TAUNT:', ''))) }), ['outcome: taunt: -TAUNT']);
  assert.deepEqual(await signaturesFor({ one, decision: [attack, quiet], alter: everyBranch(volatiles((value) => `${value}TAUNT:`)) }), ['outcome: taunt: +TAUNT']);
});

test('a Pokemon that acts while it sleeps: Rest and other sleep have different signatures', async () => {
  const acts = everyBranch((text) => editPokemon(text, 1, 0, { [FIRST_MOVE]: usedPoint }));
  const attack: DecisionPair = ['move 1 1, move 1', quiet];
  const rest = { one: lead(['aerialace']), before: [['move 1 1, move 1', 'move 6, move 1'] as DecisionPair], decision: attack, alter: acts };
  assert.deepEqual(await signaturesFor({ ...rest, two: { ...wall, moves: ['irondefense', 'protect', 'willowisp', 'rest'] }, before: [['move 1 1, move 1', 'move 4, move 1']] }), ['outcome: cannot move: sleep by Rest: action']);
  assert.deepEqual(await signaturesFor({ one: lead(['spore']), decision: attack, alter: acts }), ['outcome: cannot move: sleep: action']);
});

test('confusion: its counter and its damage are different signatures', async () => {
  const confused = { one: lead(['irondefense']), two: { ...wall, moves: ['confuseray', 'irondefense'] }, before: [[quiet, 'move 1 1, move 1'] as DecisionPair], decision: [quiet, 'move 2, move 1'] as DecisionPair };
  assert.deepEqual(await signaturesFor({ ...confused, alter: everyBranch((text) => durations(0, '4')(text)) }).then((found) => found.filter((name) => name.endsWith('turns'))), ['outcome: confusion: CONFUSION turns']);
  const hurt: Alteration = ({ branches }) => {
    for (const branch of branches) {
      const hp = Number(branch[1].split(',')[HP]);
      const most = Number(branch[1].split(',')[HP + 1]);
      if (hp < most) branch[1] = editPokemon(branch[1], 0, 0, { [HP]: added(-5) });
    }
  };
  assert.deepEqual(await signaturesFor({ ...confused, alter: hurt }), ['outcome: confusion: hp']);
});

test('a hit on a target out of reach has one signature for every move', async () => {
  for (const move of ['waterpulse', 'aerialace']) {
    const input = { one: pokemon('Ninjask', ['dig']), two: pokemon('Umbreon', [move]), decision: ['move 1 1, move 1', 'move 1 1, move 1'] as DecisionPair };
    assert.deepEqual(await signaturesFor({ ...input, alter: hitPoints(0, 0, -30) }), ['outcome: semi-invulnerable target: hp']);
  }
});

test('weather damage to a Pokemon that is immune to it is named after the weather', async () => {
  const two = pokemon('Garchomp', ['sandstorm']);
  const alter = hitPoints(1, 0, -11);
  assert.deepEqual(await signaturesFor({ two, alter }), ['outcome: Sandstorm: hp']);
});

test('abilities exchanged by contact have one signature for both Pokemon', async () => {
  const two = { ...wall, ability: 'Wandering Spirit' };
  const one = lead(['aerialace'], { ability: 'Blaze' });
  for (const alter of [
    everyBranch((text) => editPokemon(text, 0, 0, { [ABILITY]: 'BLAZE' })),
    everyBranch((text) => editPokemon(editPokemon(text, 0, 0, { [ABILITY]: 'BLAZE' }), 1, 0, { [ABILITY]: 'WANDERINGSPIRIT' })),
  ]) {
    assert.deepEqual(await signaturesFor({ one, two, decision: ['move 1 1, move 1', quiet], alter }), ['outcome: Skill Swap without the move: ability']);
  }
});

test('probability: the signature names the random event with the wrong chance', async () => {
  const shift = (from: RegExp, share: number): Alteration => ({ branches }) => {
    const [low, high] = [branches.filter(([, text]) => from.test(text)), branches.filter(([, text]) => !from.test(text))];
    const [mass, rest] = [low, high].map((group) => group.reduce((sum, [chance]) => sum + chance, 0));
    for (const branch of low) branch[0] *= share / mass;
    for (const branch of high) branch[0] *= (100 - share) / rest;
  };
  const burned = /UMBREON[^=]*,BURN,/;
  const burn = { decision: ['move 1 1, move 1', quiet] as DecisionPair, alter: shift(burned, 70) };
  assert.deepEqual(await signaturesFor({ ...burn, one: lead(['willowisp']) }), ['probability: accuracy of Will-O-Wisp']);
  assert.deepEqual(await signaturesFor({ ...burn, one: lead(['willowisp'], { item: 'Wide Lens' }), alter: shift(burned, 85) }), ['probability: accuracy modified by Wide Lens']);
  assert.deepEqual(await signaturesFor({ ...burn, one: lead(['scald']), alter: shift(burned, 10) }), ['probability: Scald: status']);
  const paralyzed = { one: lead(['nuzzle', 'irondefense']), before: [['move 1 1, move 1', quiet] as DecisionPair], decision: ['move 2, move 1', quiet] as DecisionPair };
  assert.deepEqual(await signaturesFor({ ...paralyzed, alter: shift(/UMBREON[^=]*IRONDEFENSE;false;22/, 60) }), ['probability: cannot move: paralysis']);
});

test('options: the signature names the block and not the moves', () => {
  const free = { moves: new Map<string, string>(), switches: '', charging: '' };
  const taunted = { ...free, moves: new Map([['protect', 'Taunt'], ['rest', 'Taunt']]) };
  const signatures = (expected: string[], actual: string[], blocks = free) => optionsSignatures(expected, actual, [blocks, free]);
  assert.deepEqual(signatures(['tackle,0;none'], ['tackle,0;none', 'protect;none', 'rest;none'], taunted), ['options: extra move blocked by Taunt']);
  assert.deepEqual(signatures(['fly,0;none'], ['fly,0;none', 'fly,1;none'], { ...free, charging: 'fly' }), ['options: extra target of a charging move']);
  assert.deepEqual(signatures(['tackle,0;none', 'tackle-mega,0;none'], ['tackle,0;none']), ['options: missing Mega Evolution']);
  assert.deepEqual(signatures(['tackle,0;none'], ['tackle,0;none', 'switch a;none', 'switch b;none'], { ...free, switches: 'ingrain' }), ['options: extra switch blocked by ingrain']);
});

test('engine failures: no exit codes, no line numbers and no quantities', () => {
  assert.equal(failureSignature('crash', 'ended with code 3221225725'), failureSignature('crash', 'ended with signal SIGABRT'));
  assert.equal(failureSignature('panic', 'index 12 out of 6 @ src/a.rs:10'), failureSignature('panic', 'index 7 out of 6 @ src/a.rs:44'));
  assert.equal(failureSignature('error', 'action one: slot 0 cannot mega evolve'), failureSignature('error', 'action two: slot 1 cannot mega evolve'));
  assert.notEqual(failureSignature('panic', 'overflow @ src/a.rs:10'), failureSignature('panic', 'overflow @ src/b.rs:10'));
});
