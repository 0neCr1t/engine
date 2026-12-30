import { createHash } from 'node:crypto';
import { type Blocks, blocksOf, choose, comparedChoice, engineAction, legalActions, seedFor, seededDecision } from './choices.ts';
import { pokemonText, stateText, type TextContext } from './convert.ts';
import { enumerate, type Enumeration } from './enumerate.ts';
import { compareView, type Difference, type Mask, type Neighbour, nearest, type Outcome, type ProbabilityGroup, visibleDifferences } from './match.ts';
import { type Attempt, type Hit, mayFaintByRoll, normalize, patchConditions, trackAttempts } from './normalize.ts';
import { probabilitySignature, type WeightedLeaf } from './probability-cause.ts';
import { showdown } from './showdown.ts';
import { failureSignature, mainCause, optionsSignatures, outcomeCauses, type SignatureContext } from './signature.ts';
import { activeOwner, pokemonFacts, stateFields } from './state-text.ts';
import type {
  BattleInput,
  BattleResult,
  CompareOptions,
  DecisionPair,
  Divergence,
  DivergenceKind,
  EngineAnswer,
  EngineBridge,
  Json,
} from './types.ts';
import { isEngineFailure } from './types.ts';

export const DEFAULT_LEAF_BUDGET = 48;
export const NEGLIGIBLE_LEAF = 0.0005;
const DEFAULT_TURNS = 12;
const SMALLEST_TEAM = 4;

export interface LeafValue {
  text: string;
  hits: Hit[];
  attempts: Attempt[];
  log: string[];
}

type View = 'average' | 'full';

type OkAnswer = Extract<EngineAnswer, { kind: 'ok' }>;

function visibleLog(lines: string[]): string[] {
  const out: string[] = [];
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].startsWith('|split|')) {
      out.push(lines[++i]);
      i++;
    } else if (lines[i] && !lines[i].startsWith('|t:|') && !lines[i].startsWith('|-message')) out.push(lines[i]);
  }
  return out;
}

export function takeSnapshot(battle: any): string {
  battle.log = [];
  battle.sentLogPos = 0;
  battle.inputLog = [];
  battle.messageLog = [];
  battle.lastMoveLine = -1;
  return JSON.stringify(battle.toJSON());
}

export function restore(snapshot: string): any {
  return showdown().Battle.fromJSON(snapshot);
}

function decide(battle: any, decision: DecisionPair): void {
  const error = choose(battle, decision);
  if (error) throw new Error(error);
  battle.commitChoices();
}

export function enumerateDecision(
  snapshot: string,
  decision: DecisionPair,
  context: TextContext,
  budget: number,
  options = { collapse: true },
  minimum = NEGLIGIBLE_LEAF,
): Enumeration<LeafValue> {
  const run = (random: any): LeafValue => {
    const battle = restore(snapshot);
    const records = normalize(battle, random, options);
    trackAttempts(battle);
    decide(battle, decision);
    return { text: stateText(context, battle), ...records, log: visibleLog(battle.log) };
  };
  return enumerate(run, budget, minimum);
}

interface LeafClass extends Outcome {
  text: string;
  log: string[];
  hits: Hit[];
  full: number;
  average: number;
  members: Enumeration<LeafValue>['leaves'];
}

function leafClasses(enumeration: Enumeration<LeafValue>): LeafClass[] {
  const classes = new Map<string, LeafClass>();
  for (const leaf of enumeration.leaves) {
    const { value, full, average } = leaf;
    const known = classes.get(value.text);
    if (known) {
      known.members.push(leaf);
      known.full += full;
      known.average += average;
      continue;
    }
    classes.set(value.text, {
      text: value.text,
      log: value.log,
      hits: value.hits,
      fields: stateFields(value.text),
      probability: 0,
      full,
      average,
      members: [leaf],
    });
  }
  return [...classes.values()];
}

const branchOutcomes = (answer: OkAnswer): Outcome[] =>
  answer.branches.map(([percentage, text]) => ({ fields: stateFields(text), probability: percentage / 100 }));

const describe = (found: Difference[]): Json => found.map(({ owner, name, expected, actual }) => [owner, name, expected, actual]);

const attribute = (found: Difference[], leaf: Outcome): Difference[] =>
  found.map((difference) => ({ ...difference, owner: activeOwner(leaf.fields, difference.owner) }));

const round = (value: number) => Number(value.toFixed(6));

class DecisionComparison {
  readonly divergences: Divergence[] = [];
  readonly base: { [key: string]: Json };
  readonly decision: number;
  readonly turn: number;
  readonly context: SignatureContext;

  constructor(decision: number, turn: number, base: { [key: string]: Json }, context: SignatureContext) {
    this.decision = decision;
    this.turn = turn;
    this.base = base;
    this.context = context;
  }

  add(kind: DivergenceKind, signature: string, detail: { [key: string]: Json }): void {
    if (this.divergences.some((known) => known.signature === signature)) return;
    this.divergences.push({ kind, signature, decision: this.decision, turn: this.turn, detail: { ...this.base, ...detail } });
  }

  compare(leaves: LeafClass[], answer: OkAnswer, unexplored: number, view: View): boolean {
    const branches = branchOutcomes(answer);
    const { unmatched, groups, gaps } = compareView(leaves, branches, unexplored);
    if (!unmatched.length) {
      this.probabilities(leaves, branches, answer, groups, gaps, unexplored, view);
      return true;
    }
    const mask: Mask = { fields: new Set(), pairs: new Map() };
    for (const index of unmatched) {
      const near = nearest(leaves[index], branches);
      this.outcome(leaves[index], near, answer, view);
      if (!near) return false;
      for (const { index: field } of near.differences) mask.fields.add(field);
      mask.pairs.set(index, near.index);
    }
    const masked = compareView(leaves, branches, unexplored, mask);
    this.probabilities(leaves, branches, answer, masked.groups, masked.gaps, unexplored, view, mask.fields);
    return true;
  }

  private outcome(leaf: LeafClass, near: Neighbour | null, answer: OkAnswer, view: View): void {
    const owned = attribute(near?.differences ?? [], leaf);
    for (const { signature, differences: own } of outcomeCauses(leaf, owned, this.context)) {
      this.add('outcome', signature, {
        view,
        difference: describe(own),
        otherDifferences: describe(owned.filter((difference) => !own.includes(difference))),
        showdown: leaf.text,
        showdownProbability: round(leaf.full),
        engine: near ? answer.branches[near.index][1] : null,
        log: leaf.log,
      });
    }
  }

  private probabilities(
    leaves: LeafClass[],
    branches: Outcome[],
    answer: OkAnswer,
    groups: ProbabilityGroup[],
    gaps: ProbabilityGroup[],
    unexplored: number,
    view: View,
    masked?: Set<number>,
  ): void {
    if (!gaps.length) return;
    const excess = (gap: ProbabilityGroup) => gap.actual - gap.expected;
    const sorted = gaps.slice().sort((a, b) => excess(a) - excess(b));
    const signature = this.probabilityCause(leaves, branches, groups, sorted, view, masked);
    if (!signature) return;
    this.add('probability', signature, {
      view,
      unexplored: round(unexplored),
      classes: sorted.map((gap) => ({
        showdownProbability: round(gap.expected),
        engineProbability: round(gap.actual),
        showdown: gap.leaves.length ? leaves[gap.leaves[0]].text : null,
        engine: gap.branches.length ? answer.branches[gap.branches[0]][1] : null,
        log: gap.leaves.length ? leaves[gap.leaves[0]].log : [],
      })),
    });
  }

  private probabilityCause(
    leaves: LeafClass[],
    branches: Outcome[],
    groups: ProbabilityGroup[],
    sorted: ProbabilityGroup[],
    view: View,
    masked?: Set<number>,
  ): string | null {
    const extra = sorted.at(-1)!;
    if (!extra.leaves.length) {
      const branch = branches[extra.branches[0]];
      const near = nearest(branch, leaves, masked)!;
      const leaf = leaves[near.index];
      const causes = outcomeCauses(leaf, attribute(visibleDifferences(leaf, branch), leaf), this.context);
      const reported = causes.some(({ signature }) => this.divergences.some((known) => known.signature === signature));
      return reported ? null : `probability: only in the engine: ${mainCause(causes).signature.slice('outcome: '.length)}`;
    }
    const weighted = groups.flatMap((group) =>
      group.leaves.flatMap((index) =>
        leaves[index].members
          .filter((member) => member[view] > 0)
          .map(({ value, [view]: expected }): WeightedLeaf => ({ ...value, expected, actual: (group.actual * expected) / group.expected }))));
    return probabilitySignature(weighted, this.context);
  }
}

interface Requests {
  state: string;
  actions: [string, string];
  legal: string[][];
  blocks: Blocks[][];
}

function answerIsUsable(comparison: DecisionComparison, answer: EngineAnswer, view: string): answer is OkAnswer {
  if (answer.kind !== 'ok') {
    comparison.add(`engine-${answer.kind}`, failureSignature(answer.kind, answer.message), { view, message: answer.message });
    return false;
  }
  if (!answer.restored) comparison.add('reversal', 'reversal: the state is not restored', { view });
  return true;
}

function compareOptions(comparison: DecisionComparison, { legal, blocks }: Requests, answer: OkAnswer): void {
  legal.forEach((expected, side) => {
    const actual = new Set(answer.options[side]);
    const wanted = new Set(expected);
    const missing = expected.filter((option) => !actual.has(option)).sort();
    const extra = answer.options[side].filter((option) => !wanted.has(option)).sort();
    if (missing.length || extra.length) {
      for (const signature of optionsSignatures(expected, answer.options[side], blocks[side])) {
        comparison.add('options', signature, { side: side + 1, missing, extra });
      }
    }
  });
}

async function compareDecision(
  comparison: DecisionComparison,
  bridge: EngineBridge,
  requests: Requests,
  explore: () => Enumeration<LeafValue>,
  stats: BattleResult['stats'],
): Promise<void> {
  const { state, actions } = requests;
  const average = await bridge.ask(state, actions[0], actions[1], false);
  const enumeration = explore();
  const leaves = leafClasses(enumeration);
  stats.leaves += enumeration.leaves.length;
  stats.unexploredMass += enumeration.unexploredFull;
  if (!answerIsUsable(comparison, average, 'average')) return;
  compareOptions(comparison, requests, average);
  const view = (answer: OkAnswer, measure: View, unexplored: number) => {
    const visible = leaves.filter((leaf) => leaf[measure] > 0);
    for (const leaf of visible) leaf.probability = leaf[measure];
    const conclusive = comparison.compare(visible, answer, unexplored, measure);
    stats.probabilityChecks++;
    if (!conclusive) stats.inconclusiveChecks++;
    return conclusive;
  };
  if (!view(average, 'average', enumeration.unexploredAverage)) return;
  if (!enumeration.leaves.some(({ value }) => value.hits.some((hit) => hit.critical))) return;
  if (enumeration.leaves.some(({ value }) => value.hits.some(mayFaintByRoll))) {
    stats.probabilityChecks++;
    stats.inconclusiveChecks++;
    return;
  }
  const critical = await bridge.ask(state, actions[0], actions[1], true);
  if (answerIsUsable(comparison, critical, 'full')) view(critical, 'full', enumeration.unexploredFull);
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function startBattle(input: BattleInput): any {
  const { Battle, Teams, Dex } = showdown();
  const format = Dex.formats.get(input.format);
  if (!format.exists || format.gameType !== 'doubles' || !format.mod.startsWith('champions')) {
    throw new Error(`unsupported format: ${input.format}`);
  }
  if (input.teams.some((team) => team.length < SMALLEST_TEAM)) throw new Error(`a team needs at least ${SMALLEST_TEAM} Pokemon`);
  patchConditions(Dex.mod(format.mod));
  const battle = new Battle({ formatid: format.id, seed: input.seed });
  input.teams.forEach((team, n) => battle.setPlayer(`p${n + 1}`, { name: `Player ${n + 1}`, team: Teams.pack(team) }));
  for (const side of battle.sides) side.pokemon.forEach((pokemon: any, index: number) => (pokemon.m.roster = index));
  return battle;
}

export async function compareBattle(input: BattleInput, bridge: EngineBridge, options: CompareOptions): Promise<BattleResult> {
  const result: BattleResult = {
    id: input.id,
    pathDigest: '',
    decisions: [],
    turns: 0,
    ended: false,
    stats: { leaves: 0, unexploredMass: 0, probabilityChecks: 0, inconclusiveChecks: 0, comparedDecisions: 0, uncomparedDecisions: 0 },
    divergences: [],
    comparatorErrors: [],
  };
  const path = createHash('sha256');
  try {
    await playBattle(input, bridge, options, result, path);
  } catch (error) {
    result.comparatorErrors.push(`decision ${result.decisions.length}: ${messageOf(error)}`);
  }
  result.pathDigest = path.digest('hex');
  return result;
}

async function playBattle(
  input: BattleInput,
  bridge: EngineBridge,
  options: CompareOptions,
  result: BattleResult,
  path: ReturnType<typeof createHash>,
): Promise<void> {
  let battle = startBattle(input);
  const context: TextContext = { bench: battle.sides.map((side: any) => side.pokemon.map(pokemonText)) };
  const names = input.teams.map((team) => team.map((set) => set.name));
  const maxTurns = input.maxTurns ?? DEFAULT_TURNS;
  let state = stateText(context, battle);
  path.update(state);
  while (!battle.ended && battle.turn <= maxTurns) {
    const index = result.decisions.length;
    const { turn } = battle;
    const snapshot = takeSnapshot(battle);
    const next = restore(snapshot);
    trackAttempts(next);
    const decision = input.decisions?.[index] ?? seededDecision(next, seedFor(input.seed, index, 'choice'));
    const legal = next.sides.map((side: any) => legalActions(next, side));
    const blocks = next.sides.map((side: any) => blocksOf(next, side));
    const error = choose(next, decision);
    if (error) throw new Error(`decisions[${index}]: ${error}`);
    const actions = next.sides.map((side: any) => engineAction(next, side)) as [string, string];
    const compared = comparedChoice(next, decision);
    next.prng = new (showdown().PRNG)(seedFor(input.seed, index, 'path'));
    result.decisions.push(decision);
    if (options.onlyDecision === undefined || options.onlyDecision === index) {
      const comparison = new DecisionComparison(index, turn, { state, actions, choices: compared }, { names, before: pokemonFacts(state), dex: next.dex });
      try {
        const explore = () => enumerateDecision(snapshot, compared, context, options.leafBudget);
        await compareDecision(comparison, bridge, { state, actions, legal, blocks }, explore, result.stats);
        const failed = comparison.divergences.some(({ kind }) => isEngineFailure(kind));
        result.stats[failed ? 'uncomparedDecisions' : 'comparedDecisions']++;
      } catch (failure) {
        result.comparatorErrors.push(`decision ${index}: ${messageOf(failure)}`);
      }
      result.divergences.push(...comparison.divergences);
    }
    next.commitChoices();
    battle = next;
    state = stateText(context, battle);
    path.update(`\n${JSON.stringify(decision)}\n${state}`);
    result.turns = battle.turn;
    result.ended = battle.ended;
    if (options.onlyDecision === index) return;
  }
}
