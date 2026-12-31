import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { COMMIT, isKnown, isProbability, requireSameShowdown } from './baseline.ts';
import type { Baseline, SuiteObservation } from './baseline.ts';
import { parseJson, readBattle, readInteger, readPattern, readTextFile } from './battles.ts';
import { MAX_LEAF_BUDGET, createDirectory, openRun, requireSameRun } from './runner.ts';
import type { RunHeader } from './runner.ts';
import { InputError, isEngineFailure } from './types.ts';
import type { BattleInput, DivergenceKind, Json } from './types.ts';
import type { StoredDivergence, StoredResult } from './worker.ts';

const REPORT_FORMAT_VERSION = 1;
const MAX_REPORT_BYTES = 480 * 1024 ** 2;
const MAX_OCCURRENCES = 1000;
const MAX_DETAILS = 1000;
const MARKDOWN_CASES = 5;
const MARKDOWN_ERRORS = 50;
const MASS_UNITS = 1e6;

interface Example {
  battle: BattleInput;
  decision: number;
  turn: number;
  detail?: Json;
}

interface SignatureReport {
  signature: string;
  kind: DivergenceKind;
  issue: number | null;
  note?: string;
  count: number;
  occurrences: string[];
  omittedOccurrences: number;
  example: Example;
}

interface ResolvedReport {
  signature: string;
  issue: number | null;
  cases: string[];
}

export interface Report {
  formatVersion: number;
  suiteHash: string;
  showdownCommit: string;
  leafBudget: number;
  pathDigest: string;
  baseline: { sameSuite: boolean } | null;
  totals: {
    suiteBattles: number;
    battles: number;
    decisions: number;
    comparedDecisions: number;
    uncomparedDecisions: number;
    comparedPercentage: number;
    endedBattles: number;
    battlesWithDivergences: number;
    turns: number;
    leaves: number;
    unexploredMass: number;
    probabilityChecks: number;
    inconclusiveChecks: number;
  };
  comparatorErrors: { battles: number; messages: string[]; omittedMessages: number };
  new: SignatureReport[];
  known: SignatureReport[];
  resolved: ResolvedReport[];
}

interface Positioned<T> {
  index: number;
  order: number;
  value: T;
}

class FirstInOrder<T> {
  count = 0;
  private items: Positioned<T>[] = [];

  add(index: number, order: number, value: T): void {
    this.count++;
    this.items.push({ index, order, value });
    if (this.items.length === 2 * MAX_OCCURRENCES) this.items = this.first();
  }

  values(): T[] {
    return this.first().map(({ value }) => value);
  }

  private first(): Positioned<T>[] {
    return this.items.sort((a, b) => a.index - b.index || a.order - b.order).slice(0, MAX_OCCURRENCES);
  }
}

interface SignatureGroup {
  kind: DivergenceKind;
  occurrences: FirstInOrder<string>;
  exampleIndex: number;
  example?: Example;
}

function compareText(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function caseName(battle: string, decision: number): string {
  return `${battle}#${decision}`;
}

function* readParts(directories: string[], first: RunHeader): Generator<StoredResult> {
  const parts = first.shard.split('/')[1];
  const seen = new Uint8Array(first.suiteBattles);
  for (const directory of directories) {
    const { header, results } = openRun(directory);
    requireSameRun(first, header, directory, 'shard');
    if (header.shard.split('/')[1] !== parts) {
      throw new InputError(`${directory}: is part ${header.shard}, but the first run is part ${first.shard}`);
    }
    for (const stored of results) {
      if (seen[stored.index] === 1) {
        throw new InputError(`${directory}: battle "${stored.result.id}" is in the parts more than once`);
      }
      seen[stored.index] = 1;
      yield stored;
    }
  }
}

function keepFirstDetails(groups: Map<string, SignatureGroup>): void {
  const byExample = [...groups].sort(([a, x], [b, y]) => x.exampleIndex - y.exampleIndex || compareText(a, b));
  for (const [, { example }] of byExample.slice(MAX_DETAILS)) delete example?.detail;
}

function addToGroup(groups: Map<string, SignatureGroup>, stored: StoredResult, divergence: StoredDivergence): void {
  const { index, result, battle } = stored;
  const { signature, kind, decision, turn, detail } = divergence;
  if (!groups.has(signature) && groups.size % MAX_DETAILS === 0) keepFirstDetails(groups);
  const group = groups.get(signature) ?? { kind, occurrences: new FirstInOrder(), exampleIndex: Infinity };
  groups.set(signature, group);
  group.occurrences.add(index, decision, caseName(result.id, decision));
  if (battle !== undefined && detail !== undefined && index < group.exampleIndex) {
    const decisions = result.decisions.slice(0, decision + 1);
    group.exampleIndex = index;
    group.example = { battle: { ...battle, decisions }, decision, turn, detail };
  }
}

function describeGroups(groups: Map<string, SignatureGroup>, baseline: Baseline | null): SignatureReport[] {
  keepFirstDetails(groups);
  return [...groups]
    .map(([signature, { kind, occurrences, example }]) => {
      if (example === undefined) throw new InputError(`the runs have no example of ${JSON.stringify(signature)}`);
      const listed = occurrences.values();
      return {
        signature,
        kind,
        ...(baseline?.signatures.get(signature) ?? { issue: null }),
        count: occurrences.count,
        occurrences: listed,
        omittedOccurrences: occurrences.count - listed.length,
        example,
      };
    })
    .sort((a, b) => b.count - a.count || compareText(a.signature, b.signature));
}

function groupCasesByBattle(baseline: Baseline): Map<string, [number, string[]][]> {
  const byBattle = new Map<string, [number, string[]][]>();
  for (const [name, signatures] of baseline.cases) {
    const [battle, decision] = name.split('#');
    const cases = byBattle.get(battle) ?? [];
    cases.push([Number(decision), signatures]);
    byBattle.set(battle, cases);
  }
  return byBattle;
}

export function buildReport(directories: string[], baseline: Baseline | null): Report {
  const { header } = openRun(directories[0]);
  const { suiteHash, suiteBattles, showdownCommit, leafBudget } = header;
  if (baseline !== null) requireSameShowdown(baseline, showdownCommit);
  const totals = {
    suiteBattles,
    battles: 0,
    decisions: 0,
    comparedDecisions: 0,
    uncomparedDecisions: 0,
    comparedPercentage: 0,
    endedBattles: 0,
    battlesWithDivergences: 0,
    turns: 0,
    leaves: 0,
    unexploredMass: 0,
    probabilityChecks: 0,
    inconclusiveChecks: 0,
  };
  const sameSuite = baseline?.suiteHash === suiteHash;
  const baselineCases = baseline !== null && sameSuite ? groupCasesByBattle(baseline) : new Map();
  const newGroups = new Map<string, SignatureGroup>();
  const knownGroups = new Map<string, SignatureGroup>();
  const resolved = new Map<string, FirstInOrder<string>>();
  const errors = new FirstInOrder<string>();
  const pathDigest = Buffer.alloc(32);
  let massUnits = 0;
  let failedBattles = 0;

  for (const stored of readParts(directories, header)) {
    const { index, result } = stored;
    const { divergences } = result;
    totals.battles++;
    if (result.ended) totals.endedBattles++;
    if (divergences.length > 0) totals.battlesWithDivergences++;
    totals.turns += result.turns;
    totals.decisions += result.decisions.length;
    totals.comparedDecisions += result.stats.comparedDecisions;
    totals.uncomparedDecisions += result.stats.uncomparedDecisions;
    totals.leaves += result.stats.leaves;
    totals.probabilityChecks += result.stats.probabilityChecks;
    totals.inconclusiveChecks += result.stats.inconclusiveChecks;
    massUnits += Math.round(result.stats.unexploredMass * MASS_UNITS);
    const battleDigest = createHash('sha256').update(`${index}:${result.pathDigest}`).digest();
    for (let byte = 0; byte < pathDigest.length; byte++) pathDigest[byte] ^= battleDigest[byte];

    if (result.comparatorErrors.length > 0) failedBattles++;
    result.comparatorErrors.forEach((message, order) => errors.add(index, order, message));

    const present = new Set<string>();
    const uncompared = new Set<number>();
    for (const divergence of divergences) {
      const name = caseName(result.id, divergence.decision);
      present.add(`${name} ${divergence.signature}`);
      if (isEngineFailure(divergence.kind)) uncompared.add(divergence.decision);
      const known = baseline !== null && isKnown(baseline, suiteHash, name, divergence.signature);
      addToGroup(known ? knownGroups : newGroups, stored, divergence);
    }
    if (result.comparatorErrors.length > 0) continue;
    for (const [decision, signatures] of baselineCases.get(result.id) ?? []) {
      if (uncompared.has(decision)) continue;
      const name = caseName(result.id, decision);
      for (const signature of signatures) {
        if (present.has(`${name} ${signature}`)) continue;
        if (isProbability(signature) && result.inconclusiveDecisions.includes(decision)) continue;
        const cases = resolved.get(signature) ?? new FirstInOrder<string>();
        cases.add(index, decision, name);
        resolved.set(signature, cases);
      }
    }
  }
  totals.unexploredMass = massUnits / MASS_UNITS;
  if (totals.decisions > 0) {
    totals.comparedPercentage = Math.floor((10_000 * totals.comparedDecisions) / totals.decisions) / 100;
  }

  const messages = errors.values();
  return {
    formatVersion: REPORT_FORMAT_VERSION,
    suiteHash,
    showdownCommit,
    leafBudget,
    pathDigest: pathDigest.toString('hex'),
    baseline: baseline && { sameSuite },
    totals,
    comparatorErrors: { battles: failedBattles, messages, omittedMessages: errors.count - messages.length },
    new: describeGroups(newGroups, baseline),
    known: describeGroups(knownGroups, baseline),
    resolved: [...resolved]
      .map(([signature, cases]) => ({
        signature,
        issue: baseline?.signatures.get(signature)?.issue ?? null,
        cases: cases.values(),
      }))
      .sort((a, b) => compareText(a.signature, b.signature)),
  };
}

export function observeSuite(directory: string, otherSignatures: string[]): SuiteObservation {
  const { header } = openRun(directory);
  const cases = new Map<string, string[]>();
  const failedBattles = new Set<string>();
  const uncomparedCases = new Set<string>();
  const inconclusiveCases = new Set<string>();
  for (const { result } of readParts([directory], header)) {
    if (result.comparatorErrors.length > 0) failedBattles.add(result.id);
    for (const decision of result.inconclusiveDecisions) inconclusiveCases.add(caseName(result.id, decision));
    for (const { kind, decision, signature } of result.divergences) {
      const name = caseName(result.id, decision);
      if (isEngineFailure(kind)) uncomparedCases.add(name);
      cases.set(name, [...(cases.get(name) ?? []), signature]);
    }
  }
  const { showdownCommit, suiteHash } = header;
  return { showdownCommit, suiteHash, cases, failedBattles, uncomparedCases, inconclusiveCases, otherSignatures };
}

function code(text: string): string {
  return `\`${text.replace(/\s+/g, ' ').replaceAll('`', "'").replaceAll('|', '\\|')}\``;
}

function table(header: string[], rows: string[][]): string {
  const line = (cells: string[]) => `| ${cells.join(' | ')} |`;
  return [line(header), line(header.map(() => '---')), ...rows.map(line)].join('\n');
}

function listCases(cases: string[], count: number): string {
  const shown = cases.slice(0, MARKDOWN_CASES).map(code).join(', ');
  return count > MARKDOWN_CASES ? `${shown} and ${count - MARKDOWN_CASES} more` : shown;
}

function issueLink(issue: number | null): string {
  return issue === null ? '' : `#${issue}`;
}

function signatureTable(signatures: SignatureReport[]): string {
  if (signatures.length === 0) return 'None.';
  return table(
    ['Signature', 'Issue', 'Count', 'Cases'],
    signatures.map(({ signature, issue, count, occurrences }) => [
      code(signature),
      issueLink(issue),
      String(count),
      listCases(occurrences, count),
    ]),
  );
}

function countEngineFailures({ new: added, known }: Report): [string, number][] {
  const counts = new Map<string, number>();
  for (const { kind, signature, count } of [...added, ...known]) {
    if (isEngineFailure(kind)) counts.set(signature, (counts.get(signature) ?? 0) + count);
  }
  return [...counts].sort(([a, x], [b, y]) => y - x || compareText(a, b));
}

export function formatMarkdown(report: Report): string {
  const { totals, comparatorErrors, baseline } = report;
  const averageMass = totals.decisions === 0 ? 0 : (100 * totals.unexploredMass) / totals.decisions;
  const sections = [
    '# Showdown parity report',
    table(
      ['', ''],
      [
        ['Battles compared', `${totals.battles} of ${totals.suiteBattles}`],
        ['Decisions', String(totals.decisions)],
        ['Decisions compared', `${totals.comparedDecisions} (${totals.comparedPercentage} %)`],
        ['Decisions not compared', String(totals.uncomparedDecisions)],
        ['Showdown commit', code(report.showdownCommit)],
        ['Suite', code(report.suiteHash)],
        ['Path digest', code(report.pathDigest)],
        ['Battles that ended', String(totals.endedBattles)],
        ['Battles with divergences', String(totals.battlesWithDivergences)],
        ['Turns', String(totals.turns)],
        ['Leaf budget per decision', String(report.leafBudget)],
        ['Leaves explored', String(totals.leaves)],
        ['Unexplored probability per decision', `${averageMass.toFixed(4)} %`],
        ['Inconclusive probability checks', `${totals.inconclusiveChecks} of ${totals.probabilityChecks}`],
        ['Battles with comparator errors', String(comparatorErrors.battles)],
        ['New signatures', String(report.new.length)],
        ['Known signatures', String(report.known.length)],
        ['Resolved signatures', String(report.resolved.length)],
      ],
    ),
  ];
  if (baseline === null) {
    sections.push('The run was not compared with a baseline, so every divergence is new.');
  }
  const failures = countEngineFailures(report);
  if (failures.length > 0) {
    const rows = failures.map(([signature, count]) => [code(signature), String(count)]);
    sections.push('## Decisions not compared', table(['Signature', 'Decisions'], rows));
  }
  if (comparatorErrors.battles > 0) {
    const shown = comparatorErrors.messages.slice(0, MARKDOWN_ERRORS);
    const omitted = comparatorErrors.messages.length + comparatorErrors.omittedMessages - shown.length;
    const list = shown.map((message) => `- ${code(message)}`);
    if (omitted > 0) list.push(`- ${omitted} more`);
    sections.push('## Comparator errors', list.join('\n'));
  }
  sections.push('## New divergences', signatureTable(report.new));
  sections.push('## Known divergences', signatureTable(report.known));
  sections.push(
    '## Resolved cases',
    report.resolved.length === 0
      ? 'None.'
      : table(
          ['Signature', 'Issue', 'Cases'],
          report.resolved.map(({ signature, issue, cases }) => [
            code(signature),
            issueLink(issue),
            listCases(cases, cases.length),
          ]),
        ),
  );
  sections.push('`report.json` has up to 1,000 cases of each signature and an example to reproduce it.');
  return `${sections.join('\n\n')}\n`;
}

export function writeReport(directory: string, report: Report): void {
  createDirectory(directory);
  writeFileSync(join(directory, 'report.json'), `${JSON.stringify(report)}\n`);
  writeFileSync(join(directory, 'report.md'), formatMarkdown(report));
}

export function exitCodeOf(report: Report): number {
  if (report.comparatorErrors.battles > 0) return 2;
  return report.new.length > 0 ? 1 : 0;
}

function isSignatureList(value: unknown): boolean {
  return Array.isArray(value) && value.every((entry) => typeof entry?.signature === 'string');
}

export function readReport(file: string): Pick<Report, 'showdownCommit' | 'leafBudget' | 'new' | 'known'> {
  const report = parseJson(readTextFile(file, MAX_REPORT_BYTES), file) as Report | null;
  if (
    report?.formatVersion !== REPORT_FORMAT_VERSION ||
    !isSignatureList(report.new) ||
    !isSignatureList(report.known)
  ) {
    throw new InputError(`${file}: is not a report with format version ${REPORT_FORMAT_VERSION}`);
  }
  readPattern(report.showdownCommit, `${file}: showdownCommit`, COMMIT);
  readInteger(report.leafBudget, `${file}: leafBudget`, 1, MAX_LEAF_BUDGET);
  return report;
}

export function findExample(report: Pick<Report, 'new' | 'known'>, signature: string): Omit<Example, 'turn' | 'detail'> {
  const found = [...report.new, ...report.known].find((entry) => entry.signature === signature);
  if (found === undefined) throw new InputError(`the report does not contain the signature ${JSON.stringify(signature)}`);
  const { battle, decision } = found.example;
  if (!Number.isSafeInteger(decision) || decision < 0) throw new InputError('the example has an invalid decision');
  return { battle: readBattle(battle, 'example'), decision };
}
