import { type Enumeration } from '../../src/enumerate.ts';
import { choose, seedFor } from '../../src/choices.ts';
import { enumerateDecision, type LeafValue, restore, startBattle, takeSnapshot } from '../../src/compare.ts';
import { pokemonText, stateText, type TextContext } from '../../src/convert.ts';
import { type NormalizeOptions, trackAttempts } from '../../src/normalize.ts';
import { showdown } from '../../src/showdown.ts';
import type { BattleInput, DecisionPair, PokemonSet } from '../../src/types.ts';

export const FORMAT = 'gen9championsvgc2026regmd';
const FULL_BUDGET = 5000;
const ZERO = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
const PERFECT = { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 };

export function pokemon(species: string, moves: string[], changes: Partial<PokemonSet> = {}): PokemonSet {
  return {
    name: species,
    species,
    ability: 'No Ability',
    item: '',
    moves,
    nature: 'Serious',
    evs: { ...ZERO },
    ivs: { ...PERFECT },
    level: 50,
    gender: 'N',
    ...changes,
  };
}

const RESERVES = [
  pokemon('Umbreon', ['irondefense', 'protect']),
  pokemon('Snorlax', ['irondefense', 'protect']),
  pokemon('Garchomp', ['irondefense', 'protect']),
  pokemon('Arcanine', ['irondefense', 'protect']),
];

export function battleInput(one: PokemonSet[], two: PokemonSet[], changes: Partial<BattleInput> = {}): BattleInput {
  const team = (leads: PokemonSet[]) => [...leads, ...RESERVES.filter(({ name }) => leads.every((lead) => lead.name !== name))].slice(0, 4);
  return { id: 'test', format: FORMAT, seed: '1,2,3,4', teams: [team(one), team(two)], ...changes };
}

export const PREVIEW: DecisionPair = ['team 1234', 'team 1234'];

export interface PlayedBattle {
  battle: any;
  context: TextContext;
}

export function play(input: BattleInput, decisions: DecisionPair[], preview = [PREVIEW]): PlayedBattle {
  const battle = startBattle(input);
  const context: TextContext = { bench: battle.sides.map((side: any) => side.pokemon.map(pokemonText)) };
  trackAttempts(battle);
  for (const [index, decision] of [...preview, ...decisions].entries()) {
    const error = choose(battle, decision);
    if (error) throw new Error(`${decision.join(' / ')}: ${error}`);
    battle.prng = new (showdown().PRNG)(seedFor(input.seed, index, 'path'));
    battle.commitChoices();
  }
  return { battle, context };
}

export function textOf({ battle, context }: PlayedBattle): string {
  return stateText(context, battle);
}

export function branchesOf(
  { battle, context }: PlayedBattle,
  decision: DecisionPair,
  budget = FULL_BUDGET,
  options?: NormalizeOptions,
): Enumeration<LeafValue> {
  return enumerateDecision(takeSnapshot(restore(JSON.stringify(battle.toJSON()))), decision, context, budget, options, 0);
}

export function chanceOf(enumeration: Enumeration<LeafValue>, found: (log: string[]) => boolean, view: 'full' | 'average' = 'full'): number {
  return enumeration.leaves.filter(({ value }) => found(value.log)).reduce((sum, leaf) => sum + leaf[view], 0);
}

export const slotField = (text: string, side: number, slot: number, index: number): string =>
  text.split('/')[side].split('=')[slot === 0 ? (index === 0 ? 6 : index + 7) : index + 29];
