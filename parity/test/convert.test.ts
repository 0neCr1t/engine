import assert from 'node:assert/strict';
import { test } from 'node:test';
import { choose, legalActions } from '../src/choices.ts';
import { differences } from '../src/match.ts';
import { stateFields } from '../src/state-text.ts';
import type { DecisionPair, PokemonSet } from '../src/types.ts';
import { battleInput, play, pokemon, slotField, textOf } from './support/showdown-battle.ts';

const VOLATILES = 1;
const DURATIONS = 2;
const WISH = 11;
const MUST_SWITCH = 15;
const SAVED_MOVE = 16;
const BATON_PASS = 17;
const LAST_USED = 20;

const wall = pokemon('Umbreon', ['irondefense', 'protect', 'taunt', 'willowisp']);
const partner = pokemon('Snorlax', ['irondefense', 'protect']);
const quiet = 'move 1, move 1';

const start = (lead: PokemonSet, ...decisions: DecisionPair[]) => play(battleInput([lead, partner], [wall, partner]), decisions);
const pokemonOf = (text: string, side: number, index: number) => text.split('/')[side].split('=')[index].split(',');
const differing = (one: string, two: string) => differences({ fields: stateFields(one), probability: 1 }, { fields: stateFields(two), probability: 1 }).map(({ name }) => name);

test('the text does not change when a battle is converted twice', () => {
  const played = start(pokemon('Charizard', ['flamethrower']), ['move 1 1, move 1', quiet]);
  assert.equal(textOf(played), textOf(played));
  assert.deepEqual(differing(textOf(played), textOf(played)), []);
});

test('Baton Pass: the pause carries its flag and the pending move of the partner', () => {
  const text = textOf(play(battleInput([pokemon('Charizard', ['batonpass']), partner], [wall, pokemon('Snorlax', ['bodyslam'])]), [['move 1, move 1', 'move 1, move 1 1']]));
  assert.equal(slotField(text, 0, 0, MUST_SWITCH), 'true');
  assert.equal(slotField(text, 0, 0, BATON_PASS), 'true');
  assert.equal(slotField(text, 1, 1, SAVED_MOVE), 'BODYSLAM');
  assert.equal(text.split('/')[1].split('=')[53], '0');
});

test('a normal pivot does not carry the Baton Pass flag', () => {
  const text = textOf(start(pokemon('Charizard', ['uturn']), ['move 1 1, move 1', quiet]));
  assert.equal(slotField(text, 0, 0, MUST_SWITCH), 'true');
  assert.equal(slotField(text, 0, 0, BATON_PASS), 'false');
});

test('Wish: two turns before its residual and one after it', () => {
  const lead = pokemon('Charizard', ['wish', 'uturn', 'irondefense']);
  assert.equal(slotField(textOf(start(lead, ['move 1, move 1', quiet])), 0, 0, WISH), '1');
  const paused = play(battleInput([pokemon('Charizard', ['wish']), pokemon('Snorlax', ['uturn'])], [wall, partner]), [['move 1, move 1 1', quiet]]);
  assert.equal(slotField(textOf(paused), 0, 0, WISH), '2');
});

test('Syrup Bomb: three turns and no volatile in the last one', () => {
  const lead = pokemon('Charizard', ['syrupbomb', 'irondefense']);
  const sticky = Array.from({ length: 20 }, (_, index) =>
    play(battleInput([lead, partner], [wall, partner], { seed: `${index},2,3,4` }), [['move 1 1, move 1', quiet]]),
  ).find(({ battle }) => battle.sides[1].active[0].volatiles.syrupbomb)!;
  const { volatiles } = sticky.battle.sides[1].active[0];
  assert.match(slotField(textOf(sticky), 1, 0, VOLATILES), /SYRUPBOMB/);
  volatiles.syrupbomb.duration = 1;
  assert.doesNotMatch(slotField(textOf(sticky), 1, 0, VOLATILES), /SYRUPBOMB/);
});

test('a two-turn move keeps the volatile with its own name and the last target', () => {
  const text = textOf(start(pokemon('Charizard', ['dig']), ['move 1 2, move 1', quiet]));
  assert.equal(slotField(text, 0, 0, VOLATILES), 'DIG:');
  assert.equal(slotField(text, 0, 0, DURATIONS).split(';')[7], '2');
});

test('a Pokemon that came in during the turn is marked only while that turn is paused', () => {
  const lead = pokemon('Charizard', ['uturn']);
  const entry: DecisionPair = ['move 1 1, move 1', 'switch 3, move 1'];
  const paused = textOf(start(lead, entry));
  assert.equal(slotField(paused, 1, 0, VOLATILES), 'NEWLYSWITCHED:');
  assert.equal(slotField(paused, 0, 0, VOLATILES), '');
  const resumed = textOf(start(lead, entry, ['switch 3, pass', null]));
  assert.equal(slotField(resumed, 1, 0, VOLATILES), '');
  assert.equal(slotField(resumed, 0, 0, VOLATILES), '');
  const fainting = pokemon('Snorlax', ['selfdestruct']);
  const replacing = play(battleInput([pokemon('Charizard', ['protect']), fainting], [wall, partner]), [['move 1, move 1', 'switch 3, move 1']]);
  assert.equal(replacing.battle.requestState, 'switch');
  assert.equal(slotField(textOf(replacing), 1, 0, VOLATILES), '');
  const over = start(pokemon('Charizard', ['swift']));
  const foes = over.battle.sides[1];
  for (const benched of foes.pokemon.slice(2)) Object.assign(benched, { hp: 0, fainted: true, status: 'fnt' });
  foes.pokemonLeft = foes.active.length;
  for (const foe of foes.active) foe.hp = 1;
  assert.equal(choose(over.battle, ['move 1, switch 3', quiet]), null);
  over.battle.commitChoices();
  assert.equal(over.battle.ended, true);
  assert.equal(slotField(textOf(over), 0, 1, VOLATILES), 'NEWLYSWITCHED:');
});

test('Supreme Overlord: the count comes from the ability state even under Neutralizing Gas', () => {
  const lead = pokemon('Kingambit', ['irondefense'], { ability: 'Supreme Overlord' });
  const played = start(lead);
  assert.match(slotField(textOf(played), 0, 0, VOLATILES), /FALLEN0/);
  const [kingambit] = played.battle.sides[0].active;
  kingambit.abilityState.fallen = 2;
  assert.match(slotField(textOf(played), 0, 0, VOLATILES), /FALLEN2/);
  delete kingambit.abilityState.fallen;
  kingambit.addVolatile('gastroacid');
  assert.match(slotField(textOf(played), 0, 0, VOLATILES), /FALLEN0/);
  const gas = pokemon('Weezing', ['irondefense'], { ability: 'Neutralizing Gas' });
  const gassed = play(battleInput([lead, partner], [gas, partner]), []);
  assert.match(slotField(textOf(gassed), 0, 0, VOLATILES), /FALLEN0/);
});

test('Supreme Overlord: a later Neutralizing Gas entry preserves the zero count', () => {
  const lead = pokemon('Kingambit', ['irondefense'], { ability: 'Supreme Overlord' });
  const gas = pokemon('Weezing', ['irondefense'], { ability: 'Neutralizing Gas' });
  const played = play(battleInput([partner, lead], [wall, partner, gas]), [[quiet, 'switch 3, move 1']]);
  const kingambit = played.battle.sides[0].active[1];
  assert.equal(kingambit.ignoringAbility(), true);
  assert.equal(kingambit.abilityState.fallen, undefined);
  assert.match(slotField(textOf(played), 0, 1, VOLATILES), /FALLEN0/);
});

test('Supreme Overlord: team preview has no active count', () => {
  const lead = pokemon('Kingambit', ['irondefense'], { ability: 'Supreme Overlord' });
  const preview = play(battleInput([lead, partner], [wall, partner]), [], []);
  assert.equal(slotField(textOf(preview), 0, 0, VOLATILES), '');
});

test('Slow Start: the elapsed turns come from the ability', () => {
  const lead = pokemon('Regigigas', ['irondefense'], { ability: 'Slow Start' });
  const text = textOf(start(lead, [quiet, quiet]));
  assert.match(slotField(text, 0, 0, VOLATILES), /SLOWSTART/);
  assert.equal(slotField(text, 0, 0, DURATIONS).split(';')[3], String(start(lead, [quiet, quiet]).battle.sides[0].active[0].abilityState.counter));
});

test('Transform: the text keeps the original form', () => {
  const text = textOf(start(pokemon('Ditto', ['transform']), ['move 1 1, move 1', quiet]));
  const [current, original] = text.split('/')[0].split('=')[0].split(',t:');
  assert.equal(current.split(',')[0], 'UMBREON');
  assert.equal(original.split('~')[0], 'DITTO');
});

test('Transform: a wrong snapshot is one difference and the change of type is not', () => {
  const text = textOf(start(pokemon('Ditto', ['transform']), ['move 1 1, move 1', quiet]));
  assert.notEqual(text.replace('TRANSFORM;', 'PROTECT;'), text);
  assert.deepEqual(differing(text, text.replace('TRANSFORM;', 'PROTECT;')), ['original']);
  assert.deepEqual(differing(text, text.replace('TRANSFORMED:', 'TRANSFORMED:TYPECHANGE:')), []);
});

test('Transform: a fainted Pokemon is not compared as transformed', () => {
  const played = start(pokemon('Ditto', ['transform']), ['move 1 1, move 1', quiet]);
  played.battle.sides[0].active[0].hp = 0;
  const text = textOf(played);
  assert.deepEqual(differing(text, text.replace(/,t:DITTO[^=]*/, '')), []);
});

test('a flinch in a pause only counts when the Pokemon may still move', () => {
  const played = play(battleInput([pokemon('Charizard', ['uturn']), pokemon('Ninjask', ['irondefense'])], [wall, partner]), [['move 1 1, move 1', quiet]]);
  const text = textOf(played);
  const flinched = (value: string) => {
    const parts = value.split('/');
    const fields = parts[0].split('=');
    fields[30] = `FLINCH:${fields[30]}`;
    return [fields.join('='), ...parts.slice(1)].join('/');
  };
  assert.deepEqual(differing(text, flinched(text)), []);
  const instructed = text.replace('PROTECT;', 'INSTRUCT;');
  assert.deepEqual(differing(instructed, flinched(instructed)), ['volatiles']);
});

test('a partial trap whose source has left is not converted', () => {
  const played = start(pokemon('Charizard', ['firespin']), ['move 1 1, move 1', quiet]);
  const [trapped] = played.battle.sides[1].active;
  trapped.addVolatile('partiallytrapped', played.battle.sides[0].active[0], played.battle.dex.moves.get('firespin'));
  assert.match(slotField(textOf(played), 1, 0, VOLATILES), /PARTIALLYTRAPPED/);
  played.battle.sides[0].active[0].hp = 0;
  assert.doesNotMatch(slotField(textOf(played), 1, 0, VOLATILES), /PARTIALLYTRAPPED/);
});

test('Quash: a pending move keeps its delayed order', () => {
  const lead = pokemon('Charizard', ['quash']);
  const fast = pokemon('Garchomp', ['uturn']);
  const played = play(battleInput([lead, fast], [wall, partner]), [['move 1 2, move 1 1', quiet]]);
  assert.equal(slotField(textOf(played), 0, 1, MUST_SWITCH), 'true');
  const pending = played.battle.queue.list.find((action: any) => action.choice === 'move' && action.pokemon.name === 'Umbreon');
  pending.order = 201;
  assert.match(slotField(textOf(played), 1, 0, VOLATILES), /SAVEDQUASH/);
});

test('Rest and other sleep use different counters', () => {
  const rested = pokemonOf(textOf(play(battleInput([pokemon('Charizard', ['rest', 'willowisp']), partner], [pokemon('Umbreon', ['willowisp', 'irondefense']), partner]), [
    ['move 2 1, move 1', 'move 2, move 1'],
    ['move 1, move 1', 'move 2, move 1'],
  ])), 0, 0);
  assert.deepEqual([rested[18], rested[19], rested[20]], ['NONE', '0', '0']);
  const slept = pokemonOf(textOf(start(pokemon('Charizard', ['spore']), ['move 1 1, move 1', quiet])), 1, 0);
  assert.deepEqual([slept[18], slept[19], slept[20]], ['SLEEP', '0', '1']);
});

test('Mega Evolution: the flag follows the species and the option disappears for the team', () => {
  const lead = pokemon('Charizard', ['flamethrower'], { item: 'Charizardite Y' });
  const before = start(lead);
  assert.ok(legalActions(before.battle, before.battle.sides[0]).includes('flamethrower-mega,0;irondefense'));
  const after = start(lead, ['move 1 1 mega, move 1', quiet]);
  assert.equal(pokemonOf(textOf(after), 0, 0)[0], 'CHARIZARDMEGAY');
  assert.equal(pokemonOf(textOf(after), 0, 0)[26], 'true');
  assert.ok(!legalActions(after.battle, after.battle.sides[0]).some((option) => option.includes('-mega')));
});

test('last used move: the first aborted attempt counts and later ones do not replace it', () => {
  const lead = pokemon('Charizard', ['spore', 'irondefense']);
  const asleep = Array.from({ length: 20 }, (_, index) =>
    play(battleInput([lead, partner], [wall, partner], { seed: `${index},2,3,4` }), [
      ['move 1 1, move 1', 'move 3 1, move 1'],
      ['move 2, move 1', 'move 4 1, move 1'],
    ]),
  ).find(({ battle }) => battle.sides[1].active[0].status === 'slp' && battle.sides[1].active[0].activeMoveActions === 2)!;
  assert.equal(asleep.battle.sides[1].active[0].lastMove, null);
  assert.equal(slotField(textOf(asleep), 1, 0, LAST_USED), 'move:2');
});

test('last used move: Struggle does not change it', () => {
  const played = start(pokemon('Charizard', ['flamethrower', 'irondefense']), ['move 2, move 1', quiet]);
  const [charizard] = played.battle.sides[0].active;
  assert.equal(slotField(textOf(played), 0, 0, LAST_USED), 'move:1');
  played.battle.actions.runMove('struggle', charizard, 1);
  assert.equal(charizard.lastMove.id, 'struggle');
  assert.equal(slotField(textOf(played), 0, 0, LAST_USED), 'move:1');
});

test('a Pokemon that has not moved since it entered keeps the switch mark', () => {
  const text = textOf(start(pokemon('Charizard', ['flamethrower']), ['switch 3, move 1', quiet]));
  assert.equal(slotField(text, 0, 0, LAST_USED), 'switch:2');
});

test('the protect counter of a newcomer is ignored only in a pause', () => {
  const paused = textOf(start(pokemon('Charizard', ['uturn']), ['move 1 1, move 1', quiet]));
  const sideOf = (text: string) => text.split('/')[1].split('=');
  const withFields = (text: string, changes: Record<number, string>) => {
    const parts = text.split('/');
    const fields = sideOf(text);
    for (const [index, value] of Object.entries(changes)) fields[Number(index)] = value;
    parts[1] = fields.join('=');
    return parts.join('/');
  };
  const secondLastUsed = 29 + LAST_USED;
  const newcomer = { [secondLastUsed]: 'switch:1' };
  assert.deepEqual(differing(withFields(paused, { ...newcomer, 51: '0' }), withFields(paused, { ...newcomer, 51: '2' })), []);
  assert.deepEqual(differing(withFields(paused, { [secondLastUsed]: 'move:0', 51: '0' }), withFields(paused, { [secondLastUsed]: 'move:0', 51: '2' })), ['protectStreak']);
  const complete = textOf(start(pokemon('Charizard', ['flamethrower']), [quiet.replace('move 1', 'move 1 1'), quiet]));
  assert.deepEqual(differing(withFields(complete, { ...newcomer, 51: '0' }), withFields(complete, { ...newcomer, 51: '2' })), ['protectStreak']);
});

test('No Retreat: its own trap is not a second difference', () => {
  const text = textOf(start(pokemon('Falinks', ['noretreat']), [quiet, quiet]));
  assert.match(slotField(text, 0, 0, VOLATILES), /NORETREAT:TRAPPED/);
  assert.deepEqual(differing(text, text.replace('NORETREAT:TRAPPED:', 'NORETREAT:')), []);
});

test('the last target only counts when Instruct can read it and the Pokemon has moved', () => {
  const played = start(pokemon('Charizard', ['flamethrower', 'instruct']), ['move 1 1, move 1', quiet]);
  const text = textOf(played);
  const moved = text.replace(slotField(text, 0, 0, DURATIONS), '0;0;0;0;0;0;0;2');
  assert.notEqual(moved, text);
  assert.deepEqual(differing(text, moved), ['lastTarget']);
  assert.deepEqual(differing(text.replaceAll('INSTRUCT;', 'TACKLE;'), moved.replaceAll('INSTRUCT;', 'TACKLE;')), []);
  const entered = (value: string) => value.replace(slotField(text, 0, 0, LAST_USED), 'switch:0');
  assert.deepEqual(differing(entered(text), entered(moved)), []);
});
