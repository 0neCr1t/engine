import { writeFileSync } from 'node:fs';
import type { BattleInput, PokemonSet } from '../../src/types.ts';

export const COMMIT = 'a'.repeat(40);
export const HASH = 'c'.repeat(64);

function makeSet(name: string): PokemonSet {
  const stats = (value: number) => ({ hp: value, atk: value, def: value, spa: value, spd: value, spe: value });
  return {
    name,
    species: 'Pikachu',
    ability: 'Static',
    item: '',
    moves: ['Protect'],
    nature: 'Hardy',
    evs: stats(0),
    ivs: stats(31),
    level: 50,
    gender: 'M',
  };
}

export function makeBattle(id: string, format = 'fakeformat'): BattleInput {
  return { id, format, seed: '1,2,3,4', teams: [[makeSet('A')], [makeSet('B')]] };
}

export function writeBattles(file: string, battles: BattleInput[]): void {
  writeFileSync(file, JSON.stringify({ schemaVersion: 1, battles }, null, 2));
}
