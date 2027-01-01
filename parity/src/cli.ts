import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import type { ParseArgsOptionsConfig } from 'node:util';
import { readBaseline, readBaselineIfPresent, requireSameShowdown, updateBaseline, writeBaseline } from './baseline.ts';
import { findTeamProblems, readBattles, summarizeSuite } from './battles.ts';
import type { TeamRules } from './battles.ts';
import { buildReport, exitCodeOf, findExample, observeSuite, readReport, writeReport } from './report.ts';
import type { Report } from './report.ts';
import { MAX_LEAF_BUDGET, currentProgram, readShard, runBattles } from './runner.ts';
import type { Shard } from './runner.ts';
import { InputError } from './types.ts';
import type { BattleInput, EngineBridge } from './types.ts';
import { MAX_FIXED_SUITE, comparatorError, compareChecked, messageOf, serveBattles } from './worker.ts';
import type { CompareBattle } from './worker.ts';

const HELP = `Usage: parity <command> [options]

Commands
  generate         Create a battles file with legal teams
  validate         Check a battles file and the legality of its teams
  run              Compare the battles of a file and write a report
  report           Merge the runs of several shards into one report
  reproduce        Compare one decision again and print the detail
  update-baseline  Run the fixed suite and write its divergences to the baseline

generate --out <file> --count <n> --seed <integer>
  --format <id>         Showdown format (default gen9championsvgc2026regmd)
  --id-prefix <prefix>  Start of every battle id
  --max-turns <n>       maxTurns of every battle
  --coverage <file>     Write what the teams cover
  --isolate <file>      Items, abilities and moves that get a battle of their own

validate --battles <file>

run --battles <file> --out <directory>
  --baseline <file>     Known divergences; without it every divergence is new
  --shard <i/n>         Run only part i of n (default 1/1)
  --jobs <n>            Number of processes (default: chosen from processors and memory)
  --leaf-budget <n>     Outcomes explored per decision
  --resume              Continue the run stored in the output directory
  --bridge <file>       Engine bridge

report --out <directory> [--baseline <file>] <run directory>...

reproduce --report <report.json> --signature <signature>
reproduce --battles <file> --case <battle#decision> [--leaf-budget <n>]
  --bridge <file>       Engine bridge

update-baseline --battles <file> --baseline <file>
  --report <file>       Add the signatures of this report; can be repeated
  --out <directory>     Keep the run in this directory
  --jobs, --leaf-budget, --resume, --bridge as in run

Environment
  PARITY_BRIDGE         Default of --bridge
  SHOWDOWN_ROOT         Showdown checkout

Exit codes
  0  nothing new
  1  new divergences, or the reproduced divergence is present
  2  comparator or input error
`;

const RUN_OPTIONS = {
  battles: { type: 'string' },
  baseline: { type: 'string' },
  out: { type: 'string' },
  bridge: { type: 'string' },
  jobs: { type: 'string' },
  'leaf-budget': { type: 'string' },
  resume: { type: 'boolean' },
} satisfies ParseArgsOptionsConfig;

const MAX_JOBS = 1024;

interface RunValues {
  battles?: string;
  bridge?: string;
  jobs?: string;
  'leaf-budget'?: string;
  resume?: boolean;
}

export interface Modules {
  compare(): Promise<{ compareBattle: CompareBattle; DEFAULT_LEAF_BUDGET: number }>;
  bridge(): Promise<{ startBridge(executable: string): Promise<EngineBridge> }>;
  showdown(): Promise<{ showdown(): unknown; showdownCommit(): string; comparatorHash(): string }>;
  generate(): Promise<{ generate(argv: string[]): Promise<number> }>;
}

function required(value: string | undefined, option: string): string {
  if (value === undefined || value === '') throw new InputError(`--${option} is required`);
  return value;
}

function readCount(value: string | undefined, option: string, max: number): number | undefined {
  if (value === undefined) return undefined;
  const count = Number(value);
  if (!/^\d+$/.test(value) || count < 1 || count > max) {
    throw new InputError(`--${option} must be an integer between 1 and ${max}`);
  }
  return count;
}

function findBridge(option: string | undefined): string {
  const name = process.platform === 'win32' ? 'parity-bridge.exe' : 'parity-bridge';
  const file =
    option ?? process.env.PARITY_BRIDGE ?? join(import.meta.dirname, '..', 'bridge', 'target', 'release', name);
  if (!existsSync(file)) {
    throw new InputError(`the engine bridge ${file} does not exist; build it or use --bridge or PARITY_BRIDGE`);
  }
  return file;
}

async function loadTeamRules(modules: Modules): Promise<TeamRules> {
  const { showdown } = await modules.showdown();
  return showdown() as TeamRules;
}

async function compareIntoDirectory(
  values: RunValues,
  out: string,
  shard: Shard,
  modules: Modules,
): Promise<boolean> {
  const battlesFile = required(values.battles, 'battles');
  const jobs = readCount(values.jobs, 'jobs', MAX_JOBS);
  const leafBudget =
    readCount(values['leaf-budget'], 'leaf-budget', MAX_LEAF_BUDGET) ?? (await modules.compare()).DEFAULT_LEAF_BUDGET;
  const bridge = findBridge(values.bridge);
  const { showdownCommit, comparatorHash } = await modules.showdown();
  const finished = await runBattles({
    battlesFile,
    suite: summarizeSuite(battlesFile),
    out,
    shard,
    jobs,
    resume: values.resume ?? false,
    leafBudget,
    bridge,
    bridgeHash: createHash('sha256').update(readFileSync(bridge)).digest('hex'),
    comparatorHash: comparatorHash(),
    showdownCommit: showdownCommit(),
    program: currentProgram(),
  });
  if (!finished) console.error('interrupted; run the same command with --resume to continue');
  return finished;
}

function printSummary(report: Report): void {
  const { totals, comparatorErrors } = report;
  const count = (value: number, noun: string) => `${value} ${noun}${value === 1 ? '' : 's'}`;
  console.log(
    [
      `${totals.battles} of ${totals.suiteBattles} battles compared`,
      `${totals.comparedDecisions} of ${totals.decisions} decisions compared (${totals.comparedPercentage} %)`,
      `${count(totals.uncomparedDecisions, 'decision')} not compared`,
      count(report.new.length, 'new signature'),
      count(report.known.length, 'known signature'),
      count(report.resolved.length, 'resolved signature'),
      `${count(comparatorErrors.battles, 'battle')} with comparator errors`,
    ].join(', '),
  );
}

async function validate(argv: string[], modules: Modules): Promise<number> {
  const { values } = parseArgs({ args: argv, options: { battles: { type: 'string' } } });
  const file = required(values.battles, 'battles');
  const { battles } = summarizeSuite(file);
  const teamRules = await loadTeamRules(modules);
  let illegal = 0;
  for (const { battle } of readBattles(file)) {
    const problems = findTeamProblems(battle, teamRules);
    if (problems.length > 0) illegal++;
    for (const problem of problems) console.error(comparatorError(battle.id, problem));
  }
  console.log(`${battles - illegal} of ${battles} battles are valid`);
  return illegal > 0 ? 2 : 0;
}

async function run(argv: string[], modules: Modules): Promise<number> {
  const { values } = parseArgs({
    args: argv,
    options: { ...RUN_OPTIONS, shard: { type: 'string', default: '1/1' } },
  });
  const out = required(values.out, 'out');
  const shard = readShard(values.shard, '--shard');
  const baseline = values.baseline === undefined ? null : readBaseline(values.baseline);
  if (baseline !== null) requireSameShowdown(baseline, (await modules.showdown()).showdownCommit());
  if (!(await compareIntoDirectory(values, out, shard, modules))) return 2;
  const report = buildReport([out], baseline);
  writeReport(out, report);
  printSummary(report);
  return exitCodeOf(report);
}

function report(argv: string[]): number {
  const { values, positionals } = parseArgs({
    args: argv,
    options: { out: { type: 'string' }, baseline: { type: 'string' } },
    allowPositionals: true,
  });
  const out = required(values.out, 'out');
  if (positionals.length === 0) throw new InputError('report needs at least one run directory');
  const merged = buildReport(positionals, values.baseline === undefined ? null : readBaseline(values.baseline));
  writeReport(out, merged);
  printSummary(merged);
  const missing = merged.totals.suiteBattles - merged.totals.battles;
  if (missing > 0) console.error(`${missing} battles of the suite are missing`);
  return missing > 0 ? 2 : exitCodeOf(merged);
}

function findCase(file: string, name: string): { battle: BattleInput; decision: number } {
  const match = /^([A-Za-z0-9._-]{1,64})#(\d{1,4})$/.exec(name);
  if (match === null) throw new InputError('--case must be <battle>#<decision>');
  for (const { battle } of readBattles(file)) {
    if (battle.id === match[1]) return { battle, decision: Number(match[2]) };
  }
  throw new InputError(`${file}: does not contain the battle "${match[1]}"`);
}

async function reproduce(argv: string[], modules: Modules): Promise<number> {
  const { values } = parseArgs({
    args: argv,
    options: {
      report: { type: 'string' },
      signature: { type: 'string' },
      battles: { type: 'string' },
      case: { type: 'string' },
      'leaf-budget': { type: 'string' },
      bridge: { type: 'string' },
    },
  });
  const { signature } = values;
  const fromReport = values.report !== undefined && signature !== undefined;
  const fromBattles = values.battles !== undefined && values.case !== undefined;
  if (fromReport === fromBattles) {
    throw new InputError('reproduce needs either --report and --signature or --battles and --case');
  }
  const { compareBattle, DEFAULT_LEAF_BUDGET } = await modules.compare();
  const requestedBudget = readCount(values['leaf-budget'], 'leaf-budget', MAX_LEAF_BUDGET);
  let leafBudget = requestedBudget ?? DEFAULT_LEAF_BUDGET;
  let found: { battle: BattleInput; decision: number };
  if (fromReport) {
    const source = readReport(values.report as string);
    found = findExample(source, signature);
    leafBudget = requestedBudget ?? source.leafBudget;
    if (source.showdownCommit !== (await modules.showdown()).showdownCommit()) {
      console.error(`the report belongs to another Showdown commit, ${source.showdownCommit}`);
    }
  } else {
    found = findCase(values.battles as string, values.case as string);
  }
  const { battle, decision } = found;
  const teamRules = await loadTeamRules(modules);
  const { startBridge } = await modules.bridge();
  const bridge = await startBridge(findBridge(values.bridge));
  try {
    const comparator = { compareBattle, bridge, teamRules };
    const result = await compareChecked(battle, comparator, { leafBudget, onlyDecision: decision });
    const divergences = result.divergences.filter((divergence) => divergence.decision === decision);
    const { comparatorErrors } = result;
    console.log(JSON.stringify({ battle, decision, leafBudget, divergences, comparatorErrors }, null, 2));
    if (comparatorErrors.length > 0) return 2;
    const { length } = result.decisions;
    if (decision >= length) {
      throw new InputError(`battle "${battle.id}" has no decision ${decision}; use one between 0 and ${length - 1}`);
    }
    if (!fromReport) return divergences.length > 0 ? 1 : 0;
    const reproduced = divergences.some((divergence) => divergence.signature === signature);
    console.error(reproduced ? 'the divergence is present' : 'the divergence is not present');
    return reproduced ? 1 : 0;
  } finally {
    await bridge.close();
  }
}

async function updateBaselineFile(argv: string[], modules: Modules): Promise<number> {
  const { values } = parseArgs({
    args: argv,
    options: { ...RUN_OPTIONS, report: { type: 'string', multiple: true, default: [] } },
  });
  const file = required(values.baseline, 'baseline');
  const previous = readBaselineIfPresent(file);
  if (summarizeSuite(required(values.battles, 'battles')).battles > MAX_FIXED_SUITE) {
    throw new InputError(`the fixed suite can have at most ${MAX_FIXED_SUITE} battles; use --report for larger runs`);
  }
  const otherSignatures = values.report.flatMap((path) => {
    const source = readReport(path);
    return [...source.new, ...source.known].map(({ signature }) => signature);
  });
  const out = values.out ?? mkdtempSync(join(tmpdir(), 'parity-'));
  try {
    if (!(await compareIntoDirectory(values, out, { index: 1, count: 1 }, modules))) return 2;
    const observed = observeSuite(out, otherSignatures);
    const updated = updateBaseline(previous, observed);
    writeBaseline(file, updated);
    const before = previous?.signatures ?? new Map();
    const added = [...updated.signatures.keys()].filter((signature) => !before.has(signature)).length;
    const removed = [...before.keys()].filter((signature) => !updated.signatures.has(signature)).length;
    console.log(`${updated.signatures.size} signatures in the baseline, ${added} added, ${removed} removed`);
    const failed = observed.failedBattles.size;
    if (failed > 0) console.error(`${failed} battles had comparator errors and keep their previous cases`);
    return failed > 0 ? 2 : 0;
  } finally {
    if (values.out === undefined) rmSync(out, { recursive: true, force: true });
  }
}

async function worker([bridgeFile, leafBudget, suiteBattles]: string[], modules: Modules): Promise<never> {
  const { compareBattle } = await modules.compare();
  const { startBridge } = await modules.bridge();
  const teamRules = await loadTeamRules(modules);
  const bridge = await startBridge(bridgeFile);
  const options = { leafBudget: Number(leafBudget) };
  try {
    await serveBattles({ compareBattle, bridge, teamRules }, options, Number(suiteBattles));
  } finally {
    await bridge.close();
  }
  process.exit();
}

export async function runCommand(argv: string[], modules: Modules): Promise<number> {
  const [command, ...rest] = argv;
  try {
    if (command === undefined || argv.includes('--help')) {
      console.log(HELP);
      return command === undefined ? 2 : 0;
    }
    switch (command) {
      case 'generate':
        return await (await modules.generate()).generate(rest);
      case 'validate':
        return await validate(rest, modules);
      case 'run':
        return await run(rest, modules);
      case 'report':
        return report(rest);
      case 'reproduce':
        return await reproduce(rest, modules);
      case 'update-baseline':
        return await updateBaselineFile(rest, modules);
      case 'worker':
        return await worker(rest, modules);
      default:
        throw new InputError(`unknown command ${JSON.stringify(command)}; use --help`);
    }
  } catch (error) {
    console.error(`error: ${messageOf(error)}`);
    return 2;
  }
}

export function main(argv: string[]): Promise<number> {
  return runCommand(argv, {
    compare: () => import('./compare.ts'),
    bridge: () => import('./bridge.ts'),
    showdown: () => import('./showdown.ts'),
    generate: () => import('./generate.ts'),
  });
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
