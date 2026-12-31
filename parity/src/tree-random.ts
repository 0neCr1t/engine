const SMALL_RANGE = 10;

export interface TreeNode {
  weights: number[];
  average: number[];
  choice: number;
  relevant?: () => boolean;
}

export type ShufflePolicy = (items: any[], start: number, end: number) => void;

export function permutation<T>(items: T[], index: number): T[] {
  const left = items.slice();
  const out: T[] = [];
  for (let size = left.length; size > 0; size--) {
    out.push(left.splice(index % size, 1)[0]);
    index = Math.floor(index / size);
  }
  return out;
}

export function factorial(count: number): number {
  return count < 2 ? 1 : count * factorial(count - 1);
}

export class TreeRandom {
  readonly nodes: TreeNode[] = [];
  readonly prefix: number[];
  calls = 0;
  muted = 0;
  fixed: number | undefined;
  critical = false;
  thresholds: number[][] = [];
  onShuffle: ShufflePolicy = (items, start, end) => this.shuffleAll(items, start, end);

  constructor(prefix: number[] = []) {
    this.prefix = prefix;
  }

  branch(weights: number[], average = weights, relevant?: () => boolean): number {
    this.calls++;
    const position = this.nodes.length;
    let choice = this.prefix[position];
    if (choice === undefined) {
      choice = 0;
      if (!relevant) {
        for (let i = 1; i < weights.length; i++) {
          if (Math.max(weights[i], average[i]) > Math.max(weights[choice], average[choice]) + 1e-12) choice = i;
        }
      }
    }
    this.nodes.push({ weights, average, choice, relevant });
    return choice;
  }

  uniform(count: number): number {
    return count < 2 ? 0 : this.branch(new Array(count).fill(1 / count));
  }

  takeFixed(): number | undefined {
    const value = this.fixed;
    this.fixed = undefined;
    return value;
  }

  random(from?: number, to?: number): number {
    const fixed = this.takeFixed();
    if (fixed !== undefined) return fixed;
    if (from === undefined) throw new Error('unsupported random call: random()');
    const low = to ? Math.floor(from) : 0;
    const high = Math.floor(to || from);
    if (this.muted) return low;
    if (high - low <= SMALL_RANGE) return low + this.uniform(high - low);
    const thresholds = this.thresholds.at(-1);
    if (!thresholds || low !== 0) throw new Error(`unsupported random call: random(${low}, ${high})`);
    const cuts = [0, ...new Set(thresholds.filter((value) => value > 0 && value < high)), high].sort((a, b) => a - b);
    if (cuts.length === 2) return 0;
    return cuts[this.branch(cuts.slice(1).map((cut, i) => (cut - cuts[i]) / high))];
  }

  randomChance(numerator: number, denominator: number): boolean {
    if (numerator >= denominator) return true;
    if (numerator <= 0) return false;
    const chance = numerator / denominator;
    return this.branch([chance, 1 - chance], this.critical ? [0, 1] : undefined) === 0;
  }

  sample<T>(items: readonly T[]): T {
    const fixed = this.takeFixed();
    if (fixed !== undefined) return fixed as T;
    if (!items.length) throw new RangeError('Cannot sample an empty array');
    if (this.muted) return items[0];
    const distinct = [...new Set(items)];
    if (distinct.length === 1) return distinct[0];
    return distinct[this.branch(distinct.map((value) => items.filter((item) => item === value).length / items.length))];
  }

  shuffle<T>(items: T[], start = 0, end = items.length): void {
    if (end - start < 2) return;
    this.onShuffle(items, start, end);
  }

  shuffleAll(items: any[], start: number, end: number, relevant?: () => boolean): void {
    const count = factorial(end - start);
    if (count > 720) throw new Error(`unsupported tie between ${end - start} effects`);
    const choice = this.branch(new Array(count).fill(1 / count), undefined, relevant);
    items.splice(start, end - start, ...permutation(items.slice(start, end), choice));
  }

  getSeed(): string {
    return '0,0,0,0';
  }
}

