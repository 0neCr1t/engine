import type { Attempt, Hit } from './normalize.ts';
import { FAILED, segments, type SignatureContext, sourceOf, statusName } from './signature.ts';

export interface WeightedLeaf {
  log: string[];
  hits: Hit[];
  attempts: Attempt[];
  expected: number;
  actual: number;
}

interface Child {
  line: string | undefined;
  leaves: WeightedLeaf[];
  expected: number;
  actual: number;
}

interface Fork {
  position: number;
  children: Child[];
  expected: number;
  actual: number;
}

const ACCURACY_ERROR = 0.015;
const INVOLVED_SHARE = 0.1;
const FAINT_BY_ROLL = 'faint by the damage roll';

const sum = (leaves: WeightedLeaf[], measure: 'expected' | 'actual') => leaves.reduce((total, leaf) => total + leaf[measure], 0);

function forksOf(leaves: WeightedLeaf[], position = 0): Fork[] {
  if (leaves.length < 2) return [];
  const groups = [...Map.groupBy(leaves, ({ log }) => log[position])];
  if (groups.length === 1) return groups[0][0] === undefined ? [] : forksOf(leaves, position + 1);
  const children = groups.map(([line, own]): Child => ({ line, leaves: own, expected: sum(own, 'expected'), actual: sum(own, 'actual') }));
  const fork = { position, children, expected: sum(leaves, 'expected'), actual: sum(leaves, 'actual') };
  return [fork, ...children.flatMap((child) => (child.line === undefined ? [] : forksOf(child.leaves, position + 1)))];
}

const excess = (fork: Fork, child: Child) => child.actual - (fork.actual * child.expected) / fork.expected;

function namedChance(line: string): string {
  const [, command, , reason] = line.split('|');
  if (command === 'cant') return `cannot move: ${statusName(reason)}`;
  if (line.endsWith('|[fatigue]')) return 'lockedmove';
  if (command === 'move') return line.includes('|[from] move: ') ? sourceOf(line) : '';
  return ['-activate', '-end'].includes(command) || line.includes('[from]') ? sourceOf(line) || reason : '';
}

function accuracyCause(move: string, fork: Fork): string {
  const fails = ({ line = '' }: Child) => FAILED.test(line);
  const uses = fork.children.filter((child) => fails(child) || child.line?.split('|')[3] === move);
  const tried = uses.every(fails) ? fork.children : uses;
  const mass = (children: Child[], measure: 'expected' | 'actual') => children.reduce((total, child) => total + child[measure], 0);
  const hit = (measure: 'expected' | 'actual') => mass(tried.filter((child) => !fails(child)), measure) / mass(tried, measure);
  const modifiers = fork.children.flatMap(({ leaves }) => leaves.flatMap(({ attempts }) => attempts)).filter((attempt) => attempt.move === move);
  const missing = modifiers
    .flatMap((attempt) => attempt.modifiers)
    .find(({ value }) => value !== 1 && Math.abs(hit('actual') * value - hit('expected')) < ACCURACY_ERROR);
  return missing ? `accuracy modified by ${missing.name}` : `accuracy of ${move}`;
}

function causeOf(fork: Fork, context: SignatureContext): string {
  const size = (child: Child) => Number(Math.abs(excess(fork, child)).toFixed(6));
  const largest = Math.max(...fork.children.map(size));
  const sorted = fork.children.filter((child) => size(child) >= largest * INVOLVED_SHARE).sort((a, b) => size(b) - size(a) || a.expected - b.expected);
  const lines = sorted.map(({ line }) => line).filter((line) => line !== undefined);
  const { log, hits } = sorted[0].leaves[0];
  const shared = segments(log.slice(0, fork.position), context).at(-1)!;
  const named = lines.map(namedChance).find(Boolean);
  if (named) return named;
  const moves = lines.map((line) => line.split('|')).filter(([, command]) => command === 'move');
  const sameMove = moves.length > 1 && moves.every((move) => move[2] === moves[0][2] && move[3] === moves[0][3]);
  if (sameMove && moves.some((move) => move[4] !== moves[0][4])) return `target of ${moves[0][3]}`;
  if (sameMove || lines.some((line) => FAILED.test(line))) return accuracyCause(moves.at(0)?.[3] ?? shared.cause, fork);
  const damage = lines.filter((line) => line.startsWith('|-damage|') && !line.includes('[from]'));
  if (shared.move && damage.some((line) => line.endsWith('|0 fnt')) && damage.some((line) => !line.endsWith('|0 fnt'))) return FAINT_BY_ROLL;
  const critical = lines.some((line) => line.startsWith('|-crit|'));
  if (critical && shared.move) {
    const targets = hits.filter(({ move }) => move === shared.move.id).map(({ target }) => target);
    return new Set(targets).size < targets.length ? 'critical hits of a multi-hit move' : `critical hit of ${shared.cause}`;
  }
  if (moves.length > 1) return 'action order';
  const before = log[fork.position - 1] ?? '';
  const earlier = before.startsWith('|-activate|') ? namedChance(before) : '';
  const effect = lines.map((line) => line.split('|')[1]).filter((command) => command.startsWith('-')).sort()[0];
  return earlier || `${shared.cause}: ${effect?.slice(1) ?? 'end'}`;
}

export function probabilitySignature(leaves: WeightedLeaf[], context: SignatureContext, wrongDamage: boolean): string | null {
  const causes = new Map<string, number>();
  for (const fork of forksOf(leaves)) {
    if (!fork.actual) continue;
    const size = fork.children.reduce((total, child) => total + Math.abs(excess(fork, child)), 0);
    const cause = causeOf(fork, context);
    causes.set(cause, (causes.get(cause) ?? 0) + size);
  }
  const [largest] = [...causes].sort(([, a], [, b]) => b - a);
  const cause = largest?.[0] ?? 'no visible cause';
  return cause === FAINT_BY_ROLL && wrongDamage ? null : `probability: ${cause}`;
}
