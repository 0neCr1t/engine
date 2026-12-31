import { comparedChoice, legalActions } from '../../src/choices.ts';
import { compareBattle, DEFAULT_LEAF_BUDGET } from '../../src/compare.ts';
import type { BattleInput, BattleResult, DecisionPair, EngineAnswer, EngineBridge } from '../../src/types.ts';
import { branchesOf, play, PREVIEW } from './showdown-battle.ts';

export type OkAnswer = Extract<EngineAnswer, { kind: 'ok' }>;
export type Alteration = (answer: OkAnswer) => EngineAnswer | void;

export function fakeBridge(ask: (branchOnDamage: boolean) => EngineAnswer): EngineBridge {
  return { ask: async (_state, _one, _two, branchOnDamage) => ask(branchOnDamage), close: async () => {} };
}

export function mirrorAnswer(input: BattleInput, before: DecisionPair[], decision: DecisionPair, view: 'average' | 'full'): OkAnswer {
  const played = play(input, before);
  const options = played.battle.sides.map((side: any) => legalActions(played.battle, side));
  const branches = new Map<string, number>();
  for (const { value, [view]: probability } of branchesOf(played, comparedChoice(played.battle, decision)).leaves) {
    if (probability > 0) branches.set(value.text, (branches.get(value.text) ?? 0) + probability * 100);
  }
  return { kind: 'ok', options, legal: [true, true], restored: true, branches: [...branches].map(([text, chance]) => [chance, text]) };
}

export function compareMirror(input: BattleInput, before: DecisionPair[], decision: DecisionPair, alter: Alteration = () => {}): Promise<BattleResult> {
  const bridge = fakeBridge((branchOnDamage) => {
    const answer = mirrorAnswer(input, before, decision, branchOnDamage ? 'full' : 'average');
    return alter(answer) ?? answer;
  });
  const decisions = [PREVIEW, ...before, decision];
  return compareBattle({ ...input, decisions }, bridge, { leafBudget: DEFAULT_LEAF_BUDGET, onlyDecision: decisions.length - 1 });
}

export const signaturesOf = ({ divergences, comparatorErrors }: BattleResult): string[] => [
  ...new Set(divergences.map(({ signature }) => signature)),
  ...comparatorErrors.map((error) => `comparator error: ${error}`),
];

export function editPokemon(text: string, side: number, index: number, changes: Record<number, string | ((value: string) => string)>): string {
  const parts = text.split('/');
  const fields = parts[side].split('=');
  const values = fields[index].split(',');
  for (const [field, change] of Object.entries(changes)) {
    values[Number(field)] = typeof change === 'string' ? change : change(values[Number(field)]);
  }
  fields[index] = values.join();
  parts[side] = fields.join('=');
  return parts.join('/');
}

export function everyBranch(edit: (text: string) => string): Alteration {
  return ({ branches }) => {
    for (const branch of branches) branch[1] = edit(branch[1]);
  };
}
