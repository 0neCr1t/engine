import { createHash } from 'node:crypto';
import { type Blocks, blocksOf, choose, comparedChoice, engineAction, legalActions, seedFor, seededDecision } from './choices.ts';
import { pokemonText, stateText, type TextContext, unrepresented } from './convert.ts';
import { enumerate, type Enumeration } from './enumerate.ts';
import { compareView, type Difference, type Neighbour, nearest, type Outcome, type ProbabilityGroup, visibleDifferences } from './match.ts';
import { type Attempt, type Hit, normalize, patchConditions, trackAttempts } from './normalize.ts';
import { probabilitySignature, type WeightedLeaf } from './probability-cause.ts';
import { showdown } from './showdown.ts';
import { failureSignature, mainCause, optionsSignatures, outcomeCauses, type SignatureContext } from './signature.ts';
import { activeOwner, type Fields, pokemonFacts, stateFields } from './state-text.ts';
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
import { comparatorError, messageOf } from './worker.ts';

export const DEFAULT_LEAF_BUDGET = 48;
export const NEGLIGIBLE_LEAF = 0.0005;
const DEFAULT_TURNS = 12;
const SMALLEST_TEAM = 4;
const DEPENDENT_KINDS = new Set<DivergenceKind>(['options', 'outcome', 'probability']);

export interface LeafValue {
  text: string;
  hits: Hit[];
  attempts: Attempt[];
  log: string[];
  unrepresented: string[];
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
    return { text: stateText(context, battle), ...records, log: visibleLog(battle.log), unrepresented: unrepresented(battle) };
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

const keyOf = (fields: Fields) => fields.join('\n');

function leafClasses(enumeration: Enumeration<LeafValue>, dex: any): LeafClass[] {
  const classes = new Map<string, LeafClass>();
  for (const leaf of enumeration.leaves) {
    const { value, full, average } = leaf;
    const fields = stateFields(value.text, dex);
    const known = classes.get(keyOf(fields));
    if (known) {
      known.members.push(leaf);
      known.full += full;
      known.average += average;
      continue;
    }
    classes.set(keyOf(fields), {
      text: value.text,
      log: value.log,
      hits: value.hits,
      fields,
      probability: 0,
      full,
      average,
      members: [leaf],
    });
  }
  return [...classes.values()];
}

interface Branch extends Outcome {
  text: string;
}

function branchClasses({ branches }: OkAnswer, dex: any): Branch[] {
  const classes = new Map<string, Branch>();
  for (const [percentage, text] of branches) {
    const fields = stateFields(text, dex);
    const key = keyOf(fields);
    const known = classes.get(key) ?? { text, fields, probability: 0 };
    known.probability += percentage / 100;
    classes.set(key, known);
  }
  return [...classes.values()];
}

const describe = (found: Difference[]): Json => found.map(({ owner, name, expected, actual }) => [owner, name, expected, actual]);

const attribute = (found: Difference[], leaf: Outcome): Difference[] =>
  found.map((difference) => ({ ...difference, owner: activeOwner(leaf.fields, difference.owner) }));

const round = (value: number) => Number(value.toFixed(6));

class DecisionComparison {
  divergences: Divergence[] = [];
  readonly base: { [key: string]: Json };
  readonly decision: number;
  readonly turn: number;
  readonly context: SignatureContext;
  isInconclusive = false;
  private hasWrongDamage = false;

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
    const branches = branchClasses(answer, this.context.dex);
    const { pairs, groups, gaps, conclusive } = compareView(leaves, branches, unexplored);
    for (const { leaf, near } of pairs) this.outcome(leaves[leaf], near, branches, view);
    if (!branches.length) return false;
    this.probabilities(leaves, branches, groups, gaps, unexplored, view);
    return conclusive;
  }

  replaceBy(elements: Set<string>): void {
    const consequences = this.divergences.filter(({ kind, signature }) => DEPENDENT_KINDS.has(kind) || signature.startsWith('engine-error: action: '));
    if (!consequences.length) return;
    const instead = consequences.map(({ signature }) => signature).sort();
    this.divergences = this.divergences.filter((divergence) => !consequences.includes(divergence));
    for (const element of [...elements].sort()) this.add('engine-error', `engine-error: state: ${element} is not represented`, { instead });
  }

  private outcome(leaf: LeafClass, near: Neighbour | null, branches: Branch[], view: View): void {
    const owned = attribute(near?.differences ?? [], leaf);
    this.hasWrongDamage ||= owned.some(({ name }) => name === 'hp');
    for (const { signature, differences: own } of outcomeCauses(leaf, owned, this.context)) {
      this.add('outcome', signature, {
        view,
        difference: describe(own),
        otherDifferences: describe(owned.filter((difference) => !own.includes(difference))),
        showdown: leaf.text,
        showdownProbability: round(leaf.full),
        engine: near ? branches[near.index].text : null,
        log: leaf.log,
      });
    }
  }

  private probabilities(
    leaves: LeafClass[],
    branches: Branch[],
    groups: ProbabilityGroup[],
    gaps: ProbabilityGroup[],
    unexplored: number,
    view: View,
  ): void {
    if (!gaps.length) return;
    const excess = (gap: ProbabilityGroup) => gap.actual - gap.expected;
    const sorted = gaps.slice().sort((a, b) => excess(a) - excess(b));
    const signature = this.probabilityCause(leaves, branches, groups, sorted, view);
    if (!signature) return;
    this.add('probability', signature, {
      view,
      unexplored: round(unexplored),
      classes: sorted.map((gap) => ({
        showdownProbability: round(gap.expected),
        engineProbability: round(gap.actual),
        showdown: gap.leaves.length ? leaves[gap.leaves[0]].text : null,
        engine: gap.branches.length ? branches[gap.branches[0]].text : null,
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
  ): string | null {
    const extra = sorted.at(-1)!;
    if (!extra.leaves.length) {
      const branch = branches[extra.branches[0]];
      const near = nearest(branch, leaves)!;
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
    return probabilitySignature(weighted, this.context, this.hasWrongDamage);
  }
}

interface Requests {
  state: string;
  actions: [string, string];
  legal: string[][];
  blocks: Blocks[][];
  unrepresented: string[];
}

const UNDEFINED_NAME = /^state: invalid \S*::(Items|Abilities|Choices|PokemonName): (.+)$/;
const REFUSED_ACTION = /^action (one|two): (slot \d cannot |invalid target '|move does not accept target|missing target )/;
const REQUEST_ERROR = /^(state|action one|action two|request|branch_on_damage)\b/;

function isOurError(message: string, { items, abilities, moves, species }: any, unrepresented: Set<string>): boolean {
  const [, table, name] = UNDEFINED_NAME.exec(message) ?? [];
  if (table) return !{ Items: items, Abilities: abilities, Choices: moves, PokemonName: species }[table].get(name).exists;
  if (message.startsWith('action ') && unrepresented.size) return false;
  return REQUEST_ERROR.test(message) && !REFUSED_ACTION.test(message);
}

function answerIsUsable(comparison: DecisionComparison, answer: EngineAnswer, view: string, unrepresented: Set<string>): answer is OkAnswer {
  if (answer.kind !== 'ok') {
    if (answer.kind === 'error' && isOurError(answer.message, comparison.context.dex, unrepresented)) {
      throw new Error(`the engine cannot read the request: ${answer.message}`);
    }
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

function mayDamage({ hits, log }: LeafValue, dex: any): boolean {
  return hits.some((hit) => !hit.confusion) || log.some((line) => line.startsWith('|move|') && dex.moves.get(line.split('|')[3]).category !== 'Status');
}

async function compareDecision(
  comparison: DecisionComparison,
  bridge: EngineBridge,
  requests: Requests,
  explore: () => Enumeration<LeafValue>,
  stats: BattleResult['stats'],
): Promise<Set<string>> {
  const { state, actions } = requests;
  const average = await bridge.ask(state, actions[0], actions[1], false);
  const enumeration = explore();
  const leaves = leafClasses(enumeration, comparison.context.dex);
  stats.leaves += enumeration.leaves.length;
  stats.unexploredMass += enumeration.unexploredFull;
  const unrepresented = new Set([...requests.unrepresented, ...enumeration.leaves.flatMap(({ value }) => value.unrepresented)]);
  if (!answerIsUsable(comparison, average, 'average', unrepresented)) return unrepresented;
  compareOptions(comparison, requests, average);
  const view = (answer: OkAnswer, measure: View, unexplored: number) => {
    const visible = leaves.filter((leaf) => leaf[measure] > 0);
    for (const leaf of visible) leaf.probability = leaf[measure];
    const conclusive = visible.length > 0 && comparison.compare(visible, answer, unexplored, measure);
    stats.probabilityChecks++;
    if (conclusive) return;
    stats.inconclusiveChecks++;
    comparison.isInconclusive = true;
  };
  view(average, 'average', enumeration.unexploredAverage);
  const needsFull = enumeration.unexploredFull > 0 || enumeration.leaves.some(({ value }) => mayDamage(value, comparison.context.dex));
  if (!average.branches.length || !needsFull) return unrepresented;
  const full = await bridge.ask(state, actions[0], actions[1], true);
  if (answerIsUsable(comparison, full, 'full', unrepresented)) view(full, 'full', enumeration.unexploredFull);
  return unrepresented;
}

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
    inconclusiveDecisions: [],
    comparatorErrors: [],
  };
  const path = createHash('sha256');
  const progress: { decision?: number } = {};
  try {
    await playBattle(input, bridge, options, result, path, progress);
  } catch (error) {
    result.comparatorErrors.push(comparatorError(result.id, messageOf(error), progress.decision));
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
  progress: { decision?: number },
): Promise<void> {
  let battle = startBattle(input);
  const context: TextContext = { bench: battle.sides.map((side: any) => side.pokemon.map(pokemonText)) };
  const names = input.teams.map((team) => team.map((set) => set.name));
  const maxTurns = input.maxTurns ?? DEFAULT_TURNS;
  let state = stateText(context, battle);
  path.update(state);
  while (!battle.ended && battle.turn <= maxTurns) {
    const index = result.decisions.length;
    progress.decision = index;
    const { turn } = battle;
    const snapshot = takeSnapshot(battle);
    const next = restore(snapshot);
    trackAttempts(next);
    const decision = input.decisions?.[index] ?? seededDecision(next, seedFor(input.seed, index, 'choice'));
    const legal = next.sides.map((side: any) => legalActions(next, side));
    const blocks = next.sides.map((side: any) => blocksOf(next, side));
    const error = choose(next, decision);
    if (error) throw new Error(error);
    const actions = next.sides.map((side: any) => engineAction(next, side)) as [string, string];
    const compared = comparedChoice(next, decision);
    next.prng = new (showdown().PRNG)(seedFor(input.seed, index, 'path'));
    result.decisions.push(decision);
    if (options.onlyDecision === undefined || options.onlyDecision === index) {
      const comparison = new DecisionComparison(index, turn, { state, actions, choices: compared }, { names, before: pokemonFacts(state), dex: next.dex });
      try {
        const explore = () => enumerateDecision(snapshot, compared, context, options.leafBudget);
        const requests = { state, actions, legal, blocks, unrepresented: unrepresented(next) };
        const missing = await compareDecision(comparison, bridge, requests, explore, result.stats);
        if (missing.size) comparison.replaceBy(missing);
        const failed = comparison.divergences.some(({ kind }) => isEngineFailure(kind));
        result.stats[failed ? 'uncomparedDecisions' : 'comparedDecisions']++;
        if (comparison.isInconclusive) result.inconclusiveDecisions.push(index);
      } catch (failure) {
        result.comparatorErrors.push(comparatorError(result.id, messageOf(failure), index));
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
