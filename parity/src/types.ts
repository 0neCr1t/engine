export type Choice = string | null;
export type DecisionPair = [Choice, Choice];

export interface StatTable {
  hp: number;
  atk: number;
  def: number;
  spa: number;
  spd: number;
  spe: number;
}

export interface PokemonSet {
  name: string;
  species: string;
  ability: string;
  item: string;
  moves: string[];
  nature: string;
  evs: StatTable;
  ivs: StatTable;
  level: number;
  gender: 'M' | 'F' | 'N';
}

export interface BattleInput {
  id: string;
  format: string;
  seed: string;
  maxTurns?: number;
  teams: [PokemonSet[], PokemonSet[]];
  decisions?: DecisionPair[];
}

export interface BattlesFile {
  schemaVersion: 1;
  battles: BattleInput[];
}

export type EngineAnswer =
  | {
      kind: 'ok';
      options: [string[], string[]];
      legal: [boolean, boolean];
      restored: boolean;
      branches: [number, string][];
    }
  | { kind: 'error' | 'panic' | 'crash' | 'timeout'; message: string };

export interface EngineBridge {
  ask(state: string, actionOne: string, actionTwo: string, branchOnDamage: boolean): Promise<EngineAnswer>;
  close(): Promise<void>;
}

export type DivergenceKind =
  | 'options'
  | 'outcome'
  | 'probability'
  | 'engine-error'
  | 'engine-panic'
  | 'engine-crash'
  | 'engine-timeout'
  | 'reversal';

export function isEngineFailure(kind: DivergenceKind): boolean {
  return kind.startsWith('engine-') || kind === 'reversal';
}

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export interface Divergence {
  kind: DivergenceKind;
  signature: string;
  decision: number;
  turn: number;
  detail: Json;
}

export interface BattleStats {
  leaves: number;
  unexploredMass: number;
  probabilityChecks: number;
  inconclusiveChecks: number;
  comparedDecisions: number;
  uncomparedDecisions: number;
}

export interface BattleResult {
  id: string;
  pathDigest: string;
  decisions: DecisionPair[];
  turns: number;
  ended: boolean;
  stats: BattleStats;
  divergences: Divergence[];
  inconclusiveDecisions: number[];
  comparatorErrors: string[];
}

export interface CompareOptions {
  leafBudget: number;
  onlyDecision?: number;
}

export class InputError extends Error {}
