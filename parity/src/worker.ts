import { createInterface } from 'node:readline';
import { BATTLE_ID, MAX_DECISIONS, findTeamProblems } from './battles.ts';
import type { IndexedBattle, TeamRules } from './battles.ts';
import type { BattleInput, BattleResult, BattleStats, CompareOptions, Divergence, EngineBridge, Json } from './types.ts';

export const MAX_FIXED_SUITE = 2000;

const EMPTY_STATS: BattleStats = {
  leaves: 0,
  unexploredMass: 0,
  probabilityChecks: 0,
  inconclusiveChecks: 0,
  comparedDecisions: 0,
  uncomparedDecisions: 0,
};

export type CompareBattle = (
  battle: BattleInput,
  bridge: EngineBridge,
  options: CompareOptions,
) => Promise<BattleResult>;

export interface StoredDivergence extends Omit<Divergence, 'detail'> {
  detail?: Json;
}

export interface StoredResult {
  index: number;
  result: Omit<BattleResult, 'divergences'> & { divergences: StoredDivergence[] };
  battle?: BattleInput;
}

export interface Comparator {
  compareBattle: CompareBattle;
  bridge: EngineBridge;
  teamRules: TeamRules;
}

export function failedResult(battle: BattleInput, comparatorErrors: string[]): BattleResult {
  return {
    id: battle.id,
    pathDigest: '',
    decisions: [],
    turns: 0,
    ended: false,
    stats: { ...EMPTY_STATS },
    divergences: [],
    inconclusiveDecisions: [],
    comparatorErrors: comparatorErrors.map((message) => comparatorError(battle.id, message)),
  };
}

function isIndex(value: unknown, length: number): boolean {
  return Number.isInteger(value) && (value as number) >= 0 && (value as number) < length;
}

export function isStoredResult(value: any, suiteBattles: number): value is StoredResult {
  const result = value?.result;
  return (
    isIndex(value?.index, suiteBattles) &&
    typeof result?.id === 'string' &&
    BATTLE_ID.test(result.id) &&
    typeof result.pathDigest === 'string' &&
    Number.isSafeInteger(result.turns) &&
    Object.keys(EMPTY_STATS).every((key) => Number.isFinite(result.stats?.[key])) &&
    Array.isArray(result.decisions) &&
    result.decisions.length <= MAX_DECISIONS &&
    Array.isArray(result.divergences) &&
    result.divergences.every(
      (divergence: any) =>
        typeof divergence?.kind === 'string' &&
        typeof divergence.signature === 'string' &&
        isIndex(divergence.decision, result.decisions.length),
    ) &&
    Array.isArray(result.inconclusiveDecisions) &&
    result.inconclusiveDecisions.every((decision: unknown) => isIndex(decision, result.decisions.length)) &&
    Array.isArray(result.comparatorErrors) &&
    result.comparatorErrors.every((message: unknown) => typeof message === 'string')
  );
}

export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function comparatorError(id: string, message: string, decision?: number): string {
  return `${id}${decision === undefined ? '' : `#${decision}`}: ${message}`;
}

export async function compareChecked(
  battle: BattleInput,
  { compareBattle, bridge, teamRules }: Comparator,
  options: CompareOptions,
): Promise<BattleResult> {
  try {
    const problems = findTeamProblems(battle, teamRules);
    if (problems.length > 0) return failedResult(battle, problems);
    return await compareBattle(battle, bridge, options);
  } catch (error) {
    return failedResult(battle, [messageOf(error)]);
  }
}

function distinctDivergences(divergences: Divergence[]): Divergence[] {
  const found = new Map<string, Divergence>();
  for (const divergence of divergences) {
    const key = `${divergence.decision} ${divergence.signature}`;
    if (!found.has(key)) found.set(key, divergence);
  }
  return [...found.values()].sort((a, b) => a.decision - b.decision);
}

export function toStoredResult(
  { index, battle }: IndexedBattle,
  result: BattleResult,
  suiteBattles: number,
  detailed: Set<string>,
): StoredResult {
  const divergences = distinctDivergences(result.divergences).map((divergence) => {
    const { detail, ...summary } = divergence;
    if (suiteBattles > MAX_FIXED_SUITE && detailed.has(divergence.signature)) return summary;
    detailed.add(divergence.signature);
    return divergence;
  });
  const stored: StoredResult = { index, result: { ...result, divergences } };
  if (divergences.some((divergence) => 'detail' in divergence)) stored.battle = battle;
  return stored;
}

export function serveBattles(comparator: Comparator, options: CompareOptions, suiteBattles: number): Promise<void> {
  const detailed = new Set<string>();
  console.log = console.error;
  process.on('SIGINT', () => {});
  const lines = createInterface({ input: process.stdin });
  lines.on('line', async (line) => {
    const job = JSON.parse(line) as IndexedBattle;
    const result = await compareChecked(job.battle, comparator, options);
    process.stdout.write(`${JSON.stringify(toStoredResult(job, result, suiteBattles, detailed))}\n`);
  });
  process.stdout.write('ready\n');
  return new Promise((resolve) => lines.on('close', resolve));
}
