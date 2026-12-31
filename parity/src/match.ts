import { activeOwner, battleOver, type Fields, type FieldValue, fieldName } from './state-text.ts';

export const PROBABILITY_TOLERANCE = 0.005;

export interface Difference {
  index: number;
  owner: string;
  name: string;
  expected: FieldValue;
  actual: FieldValue;
}

export interface Outcome {
  fields: Fields;
  probability: number;
}

export interface ProbabilityGroup {
  expected: number;
  actual: number;
  leaves: number[];
  branches: number[];
}

export function differences(leaf: Outcome, branch: Outcome, limit = Infinity, ignored?: Set<number>): Difference[] {
  const out: Difference[] = [];
  const { fields } = leaf;
  for (let index = 0; index < fields.length; index++) {
    const expected = fields[index];
    const actual = branch.fields[index];
    if (expected === actual || ignored?.has(index)) continue;
    out.push({ index, ...fieldName(index), expected, actual });
    if (out.length >= limit) break;
  }
  return out;
}

export function toggledVolatiles({ expected, actual }: Difference): string[] {
  const [wanted, found] = [String(expected).split(','), String(actual).split(',')];
  return [...wanted.filter((item) => !found.includes(item)), ...found.filter((item) => !wanted.includes(item))].filter(Boolean);
}

const EFFECT_FIELDS: Record<string, string> = {
  substitute: 'substitute',
  trapperTurns: 'partiallytrapped',
  leechSeeder: 'leechseed',
  syrupBombTurns: 'syrupbomb',
  syrupBombSource: 'syrupbomb',
  octolockSource: 'octolock',
};

export const effectOf = (name: string): string => EFFECT_FIELDS[name] ?? (name.endsWith('Turns') ? name.slice(0, -'Turns'.length) : '');

export const isSurvival = ({ name, expected, actual }: Difference): boolean => name === 'hp' && (expected === 0) !== (actual === 0);

const endsApart = (leaf: Outcome, branch: Outcome): boolean => battleOver(leaf.fields) !== battleOver(branch.fields);

export function visibleDifferences(leaf: Outcome, branch: Outcome): Difference[] {
  const found = differences(leaf, branch);
  return found.some(isSurvival) && endsApart(leaf, branch) ? found.filter(isSurvival) : found;
}

const WEIGHTS: Record<string, number> = { active: 3, species: 2, hp: 0.9, moveLock: 0.5 };
const SURVIVAL_WEIGHT = 2;
const END_WEIGHT = 100;
const HP_WEIGHT = 0.0001;
const RIVAL_DISTANCE = 2;
const CLEARLY_CLOSER = 2;

function distance(found: Difference[], fields: Fields): number {
  const owned = Map.groupBy(found, ({ owner }) => activeOwner(fields, owner));
  let sum = 0;
  for (const own of owned.values()) {
    const hp = own.find(({ name }) => name === 'hp');
    if (hp) sum += HP_WEIGHT * Math.abs(Number(hp.expected) - Number(hp.actual));
    if (hp && isSurvival(hp)) {
      sum += SURVIVAL_WEIGHT;
      continue;
    }
    const toggled = new Set(own.filter(({ name }) => name === 'volatiles').flatMap(toggledVolatiles).map((name) => name.toLowerCase()));
    for (const name of new Set(own.map((difference) => difference.name))) {
      if (!toggled.has(effectOf(name))) sum += WEIGHTS[name] ?? 1;
    }
  }
  return sum;
}

interface Candidate {
  index: number;
  differences: Difference[];
  score: number;
}

export interface Neighbour {
  index: number;
  differences: Difference[];
  rivals: number[];
}

function isCloser(near: Difference[], far: Difference[]): boolean {
  const others = new Map(far.map((difference) => [difference.index, difference]));
  let closer = far.length > near.length;
  for (const { index, expected, actual } of near) {
    const other = others.get(index);
    if (!other) return false;
    if (typeof expected !== 'number') continue;
    const [gap, wider] = [actual, other.actual].map((value) => Math.abs(expected - Number(value)));
    if (gap > wider) return false;
    if (gap * CLEARLY_CLOSER <= wider && gap < wider) closer = true;
  }
  return closer;
}

export function nearest(leaf: Outcome, branches: Outcome[]): Neighbour | null {
  if (!branches.length) return null;
  const candidates = branches.map((branch, index): Candidate => {
    const found = differences(leaf, branch);
    if (!found.some(isSurvival) || !endsApart(leaf, branch)) return { index, differences: found, score: distance(found, leaf.fields) };
    const kept = found.filter(({ expected, actual }) => expected !== '' && actual !== '');
    return { index, differences: kept, score: END_WEIGHT + distance(kept, leaf.fields) };
  });
  const isBetter = (a: Candidate, b: Candidate) =>
    a.score < b.score || (a.score === b.score && branches[a.index].probability > branches[b.index].probability);
  const { index, differences: near, score } = candidates.reduce((best, candidate) => (isBetter(candidate, best) ? candidate : best));
  const isRival = (other: Candidate) => other.index !== index && other.score < score * RIVAL_DISTANCE && !isCloser(near, other.differences);
  return {
    index,
    differences: visibleDifferences(leaf, branches[index]),
    rivals: candidates.filter(isRival).map((other) => other.index),
  };
}

class Classes {
  private readonly leaves: Outcome[];
  private readonly branches: Outcome[];
  private readonly parent: number[];

  constructor(leaves: Outcome[], branches: Outcome[]) {
    this.leaves = leaves;
    this.branches = branches;
    this.parent = Array.from({ length: leaves.length + branches.length }, (_, index) => index);
  }

  private root(index: number): number {
    const { parent } = this;
    while (parent[index] !== index) index = parent[index] = parent[parent[index]];
    return index;
  }

  leafClass(leaf: number): number {
    return this.root(leaf);
  }

  branchClass(branch: number): number {
    return this.root(this.leaves.length + branch);
  }

  join(leaf: number, branch: number): void {
    this.parent[this.branchClass(branch)] = this.leafClass(leaf);
  }

  joinEqual(ignored?: Set<number>): void {
    this.leaves.forEach((leaf, i) =>
      this.branches.forEach((branch, j) => {
        if (!differences(leaf, branch, 1, ignored).length) this.join(i, j);
      }));
  }

  groups(): ProbabilityGroup[] {
    const groups = new Map<number, ProbabilityGroup>();
    const groupOf = (root: number) => {
      if (!groups.has(root)) groups.set(root, { expected: 0, actual: 0, leaves: [], branches: [] });
      return groups.get(root)!;
    };
    this.leaves.forEach(({ probability }, index) => {
      const group = groupOf(this.leafClass(index));
      group.expected += probability;
      group.leaves.push(index);
    });
    this.branches.forEach(({ probability }, index) => {
      const group = groupOf(this.branchClass(index));
      group.actual += probability;
      group.branches.push(index);
    });
    return [...groups.values()];
  }
}

export interface Pair {
  leaf: number;
  near: Neighbour | null;
}

export interface ViewComparison {
  pairs: Pair[];
  groups: ProbabilityGroup[];
  gaps: ProbabilityGroup[];
  conclusive: boolean;
}

function pairNearest(leaves: Outcome[], branches: Outcome[], unmatched: number[], extra: Set<number>, classes: Classes): Pair[] {
  const alone = new Set(extra);
  const pairs = unmatched.map((leaf): Pair => {
    const near = nearest(leaves[leaf], branches);
    for (const branch of near ? [near.index, ...near.rivals] : []) {
      classes.join(leaf, branch);
      alone.delete(branch);
    }
    return { leaf, near };
  });
  for (const branch of alone) {
    const { index, rivals } = nearest(branches[branch], leaves)!;
    const close = [index, ...rivals];
    if (close.some((leaf) => unmatched.includes(leaf))) for (const leaf of close) classes.join(leaf, branch);
  }
  return pairs;
}

function maskedGroups(leaves: Outcome[], branches: Outcome[], pairs: Pair[]): ProbabilityGroup[] {
  const classes = new Classes(leaves, branches);
  classes.joinEqual(new Set(pairs.flatMap(({ near }) => near?.differences.map(({ index }) => index) ?? [])));
  for (const { leaf, near } of pairs) if (near) classes.join(leaf, near.index);
  return classes.groups();
}

export function compareView(leaves: Outcome[], branches: Outcome[], unexplored: number): ViewComparison {
  const isGap = ({ expected, actual }: ProbabilityGroup) =>
    actual < expected - PROBABILITY_TOLERANCE || actual > expected + unexplored + PROBABILITY_TOLERANCE;
  const result = (pairs: Pair[], groups: ProbabilityGroup[], conclusive: boolean) => ({ pairs, groups, gaps: groups.filter(isGap), conclusive });
  const equal = new Classes(leaves, branches);
  equal.joinEqual();
  const exact = equal.groups();
  const unmatched = exact.filter((group) => !group.branches.length).flatMap((group) => group.leaves);
  if (!unmatched.length) return result([], exact, true);
  const extra = new Set(exact.filter((group) => !group.leaves.length).flatMap((group) => group.branches));
  const paired = new Classes(leaves, branches);
  for (const { leaves: own, branches: other } of exact) {
    if (own.length && other.length) for (const leaf of own) for (const branch of other) paired.join(leaf, branch);
  }
  const pairs = pairNearest(leaves, branches, unmatched, extra, paired);
  const groups = paired.groups();
  const isWrong = (group: ProbabilityGroup) => group.leaves.some((leaf) => unmatched.includes(leaf));
  const counts = (group: ProbabilityGroup) => [
    new Set(group.leaves.map((leaf) => equal.leafClass(leaf))).size,
    new Set(group.branches.map((branch) => equal.branchClass(branch))).size,
  ];
  const wrong = groups.filter(isWrong);
  const gaps = groups.filter(isGap);
  const explained =
    wrong.every((group) => counts(group).some((count) => count === 1)) &&
    wrong.filter(isGap).every((group) => counts(group).every((count) => count === 1)) &&
    !(gaps.some((group) => !group.leaves.length) && gaps.some((group) => isWrong(group) && group.actual < group.expected));
  return explained ? result(pairs, groups, true) : result(pairs, maskedGroups(leaves, branches, pairs), false);
}
