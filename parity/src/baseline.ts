import { existsSync, renameSync, writeFileSync } from 'node:fs';
import { parseJson, readObject, readPattern, readTextFile } from './battles.ts';
import { InputError } from './types.ts';

const MAX_FILE_BYTES = 64 * 1024 ** 2;
export const COMMIT = /^[0-9a-f]{40}$/;
export const HASH = /^[0-9a-f]{64}$/;
const CASE = /^[A-Za-z0-9._-]{1,64}#\d{1,4}$/;

export interface KnownSignature {
  issue: number | null;
  note?: string;
}

export interface Baseline {
  showdownCommit: string;
  suiteHash: string;
  signatures: Map<string, KnownSignature>;
  cases: Map<string, string[]>;
}

export interface SuiteObservation {
  showdownCommit: string;
  suiteHash: string;
  cases: Map<string, string[]>;
  failedBattles: Set<string>;
  uncomparedCases: Set<string>;
  inconclusiveCases: Set<string>;
  otherSignatures: string[];
}

function fail(path: string, problem: string): never {
  throw new InputError(`baseline: ${path}: ${problem}`);
}

function isShortText(value: unknown): value is string {
  return typeof value === 'string' && value.length > 0 && value.length <= 1000 && !/\p{C}/u.test(value);
}

function readKnownSignature(value: unknown, signature: string): KnownSignature {
  if (!isShortText(signature)) fail('signatures', 'a signature is empty, too long or has control characters');
  const path = `signatures[${JSON.stringify(signature)}]`;
  const { issue, note } = readObject(value, `baseline: ${path}`, ['issue'], ['note']);
  if (issue !== null && !(Number.isSafeInteger(issue) && (issue as number) > 0)) {
    fail(`${path}.issue`, 'must be a positive integer or null');
  }
  if (note !== undefined && !isShortText(note)) fail(`${path}.note`, 'must be a short text without control characters');
  return note === undefined ? { issue: issue as number | null } : { issue: issue as number | null, note };
}

export function parseBaseline(text: string): Baseline {
  const root = readObject(parseJson(text, 'baseline'), 'baseline', [
    'schemaVersion',
    'showdownCommit',
    'suiteHash',
    'signatures',
    'cases',
  ]);
  if (root.schemaVersion !== 1) fail('schemaVersion', 'must be 1');
  const entriesOf = (key: 'signatures' | 'cases') => {
    const value = root[key];
    if (typeof value !== 'object' || value === null || Array.isArray(value)) fail(key, 'must be an object');
    return Object.entries(value);
  };
  const signatures = new Map(
    entriesOf('signatures').map(([signature, known]) => [signature, readKnownSignature(known, signature)]),
  );
  const cases = new Map<string, string[]>();
  for (const [name, listed] of entriesOf('cases')) {
    const path = `cases[${JSON.stringify(name)}]`;
    readPattern(name, `baseline: ${path}`, CASE);
    if (!Array.isArray(listed) || listed.length === 0 || !listed.every((signature) => signatures.has(signature))) {
      fail(path, 'must be a list of signatures of the baseline');
    }
    cases.set(name, listed);
  }
  return {
    showdownCommit: readPattern(root.showdownCommit, 'baseline: showdownCommit', COMMIT),
    suiteHash: readPattern(root.suiteHash, 'baseline: suiteHash', HASH),
    signatures,
    cases,
  };
}

export function readBaseline(file: string): Baseline {
  return parseBaseline(readTextFile(file, MAX_FILE_BYTES));
}

export function requireSameShowdown({ showdownCommit }: Baseline, expected: string): void {
  if (showdownCommit !== expected) {
    fail('showdownCommit', `is ${showdownCommit}, but the run uses ${expected}; use update-baseline`);
  }
}

export function readBaselineIfPresent(file: string): Baseline | null {
  return existsSync(file) ? readBaseline(file) : null;
}

function sortedObject<T>(entries: Iterable<[string, T]>): Record<string, T> {
  return Object.fromEntries([...entries].sort(([a], [b]) => (a < b ? -1 : 1)));
}

export function formatBaseline({ showdownCommit, suiteHash, signatures, cases }: Baseline): string {
  const baseline = {
    schemaVersion: 1,
    showdownCommit,
    suiteHash,
    signatures: sortedObject(signatures),
    cases: sortedObject([...cases].map(([name, listed]) => [name, [...listed].sort()])),
  };
  return `${JSON.stringify(baseline, null, 2)}\n`;
}

export function writeBaseline(file: string, baseline: Baseline): void {
  const text = formatBaseline(baseline);
  parseBaseline(text);
  const temporary = `${file}.tmp`;
  writeFileSync(temporary, text);
  renameSync(temporary, file);
}

export function isProbability(signature: string): boolean {
  return signature.startsWith('probability: ');
}

export function updateBaseline(previous: Baseline | null, observed: SuiteObservation): Baseline {
  const { showdownCommit, suiteHash, failedBattles, uncomparedCases, inconclusiveCases } = observed;
  const cases = new Map(observed.cases);
  const signatures = new Map(previous?.signatures);
  if (previous?.suiteHash === suiteHash) {
    for (const [name, listed] of previous.cases) {
      const unchecked = failedBattles.has(name.split('#')[0]) || uncomparedCases.has(name);
      const kept = listed.filter((signature) => unchecked || (inconclusiveCases.has(name) && isProbability(signature)));
      if (kept.length > 0) cases.set(name, [...new Set([...kept, ...(cases.get(name) ?? [])])]);
      for (const signature of listed) signatures.delete(signature);
    }
  }
  for (const signature of [...[...cases.values()].flat(), ...observed.otherSignatures]) {
    signatures.set(signature, previous?.signatures.get(signature) ?? { issue: null });
  }
  return { showdownCommit, suiteHash, signatures, cases };
}

export function isKnown(baseline: Baseline, suiteHash: string, name: string, signature: string): boolean {
  if (!baseline.signatures.has(signature)) return false;
  return baseline.suiteHash !== suiteHash || (baseline.cases.get(name)?.includes(signature) ?? false);
}
