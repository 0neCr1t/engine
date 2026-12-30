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

export interface ViewComparison {
  unmatched: number[];
  groups: ProbabilityGroup[];
  gaps: ProbabilityGroup[];
}

export function differences(leaf: Outcome, branch: Outcome, limit = Infinity, masked?: Set<number>): Difference[] {
  const out: Difference[] = [];
  const { fields } = leaf;
  for (let index = 0; index < fields.length; index++) {
    const expected = fields[index];
    const actual = branch.fields[index];
    if (expected === actual || masked?.has(index)) continue;
    out.push({ index, ...fieldName(index), expected, actual });
    if (out.length >= limit) break;
  }
  return out;
}

export const isSurvival = ({ name, expected, actual }: Difference): boolean => name === 'hp' && (expected === 0) !== (actual === 0);

export function visibleDifferences(leaf: Outcome, branch: Outcome): Difference[] {
  const found = differences(leaf, branch);
  return battleOver(leaf.fields) === battleOver(branch.fields) ? found : found.filter(isSurvival);
}

const WEIGHTS: Record<string, number> = { active: 3, species: 2, hp: 0.9, moveLock: 0.5 };
const SURVIVAL_WEIGHT = 2;
const HP_WEIGHT = 0.0001;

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
    const names = new Set(own.map(({ name }) => name));
    for (const name of names) {
      if (!(names.has('volatiles') && name.endsWith('Turns'))) sum += WEIGHTS[name] ?? 1;
    }
  }
  return sum;
}

export interface Neighbour {
  index: number;
  differences: Difference[];
}

export function nearest(leaf: Outcome, branches: Outcome[], masked?: Set<number>): Neighbour | null {
  let best: { index: number; score: number } | null = null;
  branches.forEach((branch, index) => {
    const score = distance(differences(leaf, branch, Infinity, masked), leaf.fields) - branch.probability / 1000;
    if (!best || score < best.score) best = { index, score };
  });
  if (!best) return null;
  const { index } = best as { index: number };
  return { index, differences: visibleDifferences(leaf, branches[index]) };
}

export interface Mask {
  fields: Set<number>;
  pairs: Map<number, number>;
}

export function compareView(leaves: Outcome[], branches: Outcome[], unexplored: number, mask?: Mask): ViewComparison {
  const parent = Array.from({ length: leaves.length + branches.length }, (_, i) => i);
  const root = (index: number): number => {
    while (parent[index] !== index) index = parent[index] = parent[parent[index]];
    return index;
  };
  const unmatched: number[] = [];
  leaves.forEach((leaf, i) => {
    let found = false;
    branches.forEach((branch, j) => {
      if (mask?.pairs.get(i) !== j && differences(leaf, branch, 1, mask?.fields).length) return;
      found = true;
      parent[root(leaves.length + j)] = root(i);
    });
    if (!found) unmatched.push(i);
  });
  if (unmatched.length) return { unmatched, groups: [], gaps: [] };
  const classes = new Map<number, ProbabilityGroup>();
  const classOf = (index: number) => {
    const key = root(index);
    if (!classes.has(key)) classes.set(key, { expected: 0, actual: 0, leaves: [], branches: [] });
    return classes.get(key)!;
  };
  leaves.forEach((leaf, i) => {
    const group = classOf(i);
    group.expected += leaf.probability;
    group.leaves.push(i);
  });
  branches.forEach((branch, j) => {
    const group = classOf(leaves.length + j);
    group.actual += branch.probability;
    group.branches.push(j);
  });
  const groups = [...classes.values()];
  const gaps = groups.filter(
    ({ expected, actual }) => actual < expected - PROBABILITY_TOLERANCE || actual > expected + unexplored + PROBABILITY_TOLERANCE,
  );
  return { unmatched, groups, gaps };
}
