import { TreeRandom } from './tree-random.ts';

const MAX_RESTARTS = 8;

export interface Leaf<T> {
  value: T;
  full: number;
  average: number;
}

export interface Enumeration<T> {
  leaves: Leaf<T>[];
  unexploredFull: number;
  unexploredAverage: number;
}

interface Pending {
  prefix: number[];
  full: number;
  average: number;
  order: number;
}

const priority = (item: Pending) => Math.max(item.full, item.average);
const before = (a: Pending, b: Pending) => priority(a) - priority(b) || b.order - a.order;

class Heap {
  private readonly items: Pending[] = [];

  push(item: Pending): void {
    const items = this.items;
    let index = items.push(item) - 1;
    while (index > 0) {
      const parent = (index - 1) >> 1;
      if (before(items[index], items[parent]) <= 0) break;
      [items[index], items[parent]] = [items[parent], items[index]];
      index = parent;
    }
  }

  pop(): Pending | undefined {
    const items = this.items;
    const first = items[0];
    const last = items.pop();
    if (!items.length || !last) return first;
    items[0] = last;
    let index = 0;
    for (;;) {
      let next = index;
      for (const child of [2 * index + 1, 2 * index + 2]) {
        if (child < items.length && before(items[child], items[next]) > 0) next = child;
      }
      if (next === index) return first;
      [items[index], items[next]] = [items[next], items[index]];
      index = next;
    }
  }
}

function explore<T>(
  run: (random: TreeRandom) => T,
  budget: number,
  minimum: number,
  forced: Set<string> | null,
): Enumeration<T> | string {
  const heap = new Heap();
  const settled = new Map<string, boolean>();
  const leaves: Leaf<T>[] = [];
  let order = 0;
  let exploredFull = 0;
  let exploredAverage = 0;
  heap.push({ prefix: [], full: 1, average: 1, order: order++ });
  while (leaves.length < budget) {
    const item = heap.pop();
    if (!item || (leaves.length && priority(item) < minimum)) break;
    const random = new TreeRandom(item.prefix);
    const value = run(random);
    if (random.nodes.length < item.prefix.length) throw new Error('the enumeration is not deterministic');
    const path = random.nodes.map((node) => node.choice);
    let { full, average } = item;
    for (let i = 0; i < path.length; i++) {
      const node = random.nodes[i];
      if (node.relevant) {
        const key = path.slice(0, i).join();
        if (i < item.prefix.length) {
          if (settled.get(key) === false && node.relevant()) return key;
          continue;
        }
        const relevant = !forced || forced.has(key) || node.relevant();
        settled.set(key, relevant);
        if (!relevant) continue;
      }
      if (i < item.prefix.length) continue;
      for (let j = 0; j < node.weights.length; j++) {
        if (j === node.choice) continue;
        const next = { prefix: [...path.slice(0, i), j], full: full * node.weights[j], average: average * node.average[j], order: order++ };
        if (priority(next) > 0) heap.push(next);
      }
      full *= node.weights[node.choice];
      average *= node.average[node.choice];
    }
    leaves.push({ value, full, average });
    exploredFull += full;
    exploredAverage += average;
  }
  return {
    leaves,
    unexploredFull: Math.max(0, 1 - exploredFull),
    unexploredAverage: Math.max(0, 1 - exploredAverage),
  };
}

export function enumerate<T>(run: (random: TreeRandom) => T, budget: number, minimum = 0): Enumeration<T> {
  const forced = new Set<string>();
  for (let restart = 0; ; restart++) {
    const result = explore(run, budget, minimum, restart < MAX_RESTARTS ? forced : null);
    if (typeof result !== 'string') return result;
    forced.add(result);
  }
}
