import { spawn } from 'node:child_process';
import { appendFileSync, closeSync, existsSync, fstatSync, ftruncateSync, mkdirSync, openSync, readSync } from 'node:fs';
import { availableParallelism, freemem } from 'node:os';
import { join, resolve } from 'node:path';
import { COMMIT, HASH } from './baseline.ts';
import { MAX_BATTLES, parseJson, readBattles, readChunks, readInteger, readPattern } from './battles.ts';
import type { SuiteSummary } from './battles.ts';
import { InputError } from './types.ts';
import { failedResult, isStoredResult } from './worker.ts';
import type { StoredResult } from './worker.ts';

export const MAX_LEAF_BUDGET = 1_000_000;

const RUN_FORMAT_VERSION = 4;
const WORKER_MEMORY_BYTES = 420 * 1024 ** 2;
const USABLE_MEMORY = 0.8;
const PROGRESS_INTERVAL_MS = 10_000;
const TAIL_BYTES = 64 * 1024;
const MAX_LINE_LENGTH = 64 * 1024 ** 2;
const ATTEMPTS = 2;

export interface Shard {
  index: number;
  count: number;
}

export interface RunHeader {
  formatVersion: number;
  suiteHash: string;
  suiteBattles: number;
  showdownCommit: string;
  bridgeHash: string;
  comparatorHash: string;
  leafBudget: number;
  shard: string;
}

export interface RunRequest {
  battlesFile: string;
  suite: SuiteSummary;
  out: string;
  shard: Shard;
  jobs?: number;
  resume: boolean;
  leafBudget: number;
  bridge: string;
  bridgeHash: string;
  comparatorHash: string;
  showdownCommit: string;
  program: string[];
}

interface Worker {
  nextLine(): Promise<string | null>;
  ask(line: string): Promise<string | null>;
  finish(): Promise<string | null>;
  kill(): void;
}

export function currentProgram(): string[] {
  const script = process.argv[1];
  const isExecutable = /[\\/](~BUN|\$bunfs)[\\/]/.test(script);
  return isExecutable ? [process.execPath] : [process.execPath, ...process.execArgv, script];
}

export function automaticJobs(battles: number, processors: number, freeBytes: number): number {
  const byMemory = Math.floor((freeBytes * USABLE_MEMORY) / WORKER_MEMORY_BYTES);
  return Math.max(1, Math.min(battles, processors, byMemory));
}

export function createDirectory(directory: string): void {
  mkdirSync(resolve(directory), { recursive: true });
}

function resultsFile(directory: string): string {
  return join(directory, 'results.jsonl');
}

function* completeLines(file: string): Generator<string> {
  let pending = '';
  for (const chunk of readChunks(file)) {
    const lines = (pending + chunk).split('\n');
    pending = lines.pop() ?? '';
    if (pending.length > MAX_LINE_LENGTH) throw new InputError(`${file}: has a line that is too long`);
    yield* lines;
  }
}

function* parsedLines(file: string): Generator<{ value: unknown; path: string }, undefined> {
  let number = 0;
  for (const line of completeLines(file)) {
    const path = `${file}: line ${++number}`;
    yield { value: parseJson(line, path), path };
  }
}

export function readShard(value: string, path: string): Shard {
  const [, index, count] = (/^(\d{1,6})\/(\d{1,6})$/.exec(value) ?? []).map(Number);
  if (!(index >= 1 && index <= count)) throw new InputError(`${path} must be i/n with i between 1 and n`);
  return { index, count };
}

function belongsTo({ index, count }: Shard, battle: number): boolean {
  return battle % count === index - 1;
}

function* storedResults(
  lines: Iterable<{ value: unknown; path: string }>,
  { suiteBattles }: RunHeader,
  shard: Shard,
): Generator<StoredResult> {
  for (const { value, path } of lines) {
    if (!isStoredResult(value, suiteBattles)) throw new InputError(`${path}: is not a valid result`);
    if (!belongsTo(shard, value.index)) throw new InputError(`${path}: does not belong to its shard`);
    yield value;
  }
}

export function openRun(directory: string): { header: RunHeader; results: Iterable<StoredResult> } {
  const file = resultsFile(directory);
  if (!existsSync(file)) throw new InputError(`${directory}: does not contain a run`);
  const lines = parsedLines(file);
  const header = lines.next().value?.value as RunHeader | null | undefined;
  if (header?.formatVersion !== RUN_FORMAT_VERSION) {
    throw new InputError(`${directory}: the run does not have format version ${RUN_FORMAT_VERSION}`);
  }
  const path = (key: keyof RunHeader) => `${directory}: ${key}`;
  for (const key of ['suiteHash', 'bridgeHash', 'comparatorHash'] as const) readPattern(header[key], path(key), HASH);
  readPattern(header.showdownCommit, path('showdownCommit'), COMMIT);
  readInteger(header.suiteBattles, path('suiteBattles'), 1, MAX_BATTLES);
  readInteger(header.leafBudget, path('leafBudget'), 1, MAX_LEAF_BUDGET);
  return { header, results: storedResults(lines, header, readShard(header.shard, path('shard'))) };
}

export function requireSameRun(expected: RunHeader, actual: RunHeader, directory: string, ignored?: keyof RunHeader): void {
  const different = (Object.keys(expected) as (keyof RunHeader)[]).filter(
    (key) => key !== ignored && expected[key] !== actual[key],
  );
  if (different.length > 0) throw new InputError(`${directory}: belongs to another run, different ${different.join(', ')}`);
}

function dropUnfinishedLine(file: string): void {
  const descriptor = openSync(file, 'r+');
  try {
    const buffer = Buffer.alloc(TAIL_BYTES);
    let end = fstatSync(descriptor).size;
    while (end > 0) {
      const start = Math.max(0, end - TAIL_BYTES);
      const size = readSync(descriptor, buffer, 0, end - start, start);
      const newline = buffer.subarray(0, size).lastIndexOf('\n');
      if (newline >= 0) {
        end = start + newline + 1;
        break;
      }
      end = start;
    }
    ftruncateSync(descriptor, end);
  } finally {
    closeSync(descriptor);
  }
}

function openResults(request: RunRequest, header: RunHeader): { descriptor: number; done: Uint8Array } {
  const { out, resume } = request;
  const file = resultsFile(out);
  const done = new Uint8Array(header.suiteBattles);
  createDirectory(out);
  if (existsSync(file)) {
    if (!resume) throw new InputError(`${out}: already contains a run; use --resume or another directory`);
    dropUnfinishedLine(file);
  }
  const descriptor = openSync(file, 'a');
  if (fstatSync(descriptor).size === 0) {
    appendFileSync(descriptor, `${JSON.stringify(header)}\n`);
    return { descriptor, done };
  }
  try {
    const run = openRun(out);
    requireSameRun(header, run.header, out);
    for (const { index } of run.results) done[index] = 1;
    return { descriptor, done };
  } catch (error) {
    closeSync(descriptor);
    throw error;
  }
}

function startWorker(command: string[]): Worker {
  const [program, ...args] = command;
  const child = spawn(program, args, { stdio: ['pipe', 'pipe', 'inherit'] });
  let received = '';
  let closed = false;
  let deliver = (_line: string | null) => {};
  const close = () => {
    closed = true;
    deliver(null);
  };
  child.stdin.on('error', () => {});
  child.on('error', close);
  child.on('close', close);
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', (chunk: string) => {
    received += chunk;
    if (!received.endsWith('\n')) return;
    const line = received;
    received = '';
    deliver(line);
  });
  const nextLine = () =>
    new Promise<string | null>((resolve) => {
      if (closed) resolve(null);
      else deliver = resolve;
    });
  return {
    nextLine,
    ask(line) {
      child.stdin.write(`${line}\n`);
      return nextLine();
    },
    finish() {
      child.stdin.end();
      return nextLine();
    },
    kill() {
      child.kill();
    },
  };
}

export async function runBattles(request: RunRequest): Promise<boolean> {
  const { battlesFile, suite, shard, leafBudget, program, bridge } = request;
  const { descriptor, done } = openResults(request, {
    formatVersion: RUN_FORMAT_VERSION,
    suiteHash: suite.hash,
    suiteBattles: suite.battles,
    showdownCommit: request.showdownCommit,
    bridgeHash: request.bridgeHash,
    comparatorHash: request.comparatorHash,
    leafBudget,
    shard: `${shard.index}/${shard.count}`,
  });
  const isPending = (index: number) => belongsTo(shard, index) && done[index] === 0;
  const finishedBefore = done.reduce((sum, value) => sum + value, 0);
  const total = Math.floor((suite.battles + shard.count - shard.index) / shard.count) - finishedBefore;
  const jobs = Math.min(total, request.jobs ?? automaticJobs(total, availableParallelism(), freemem()));
  const queue = readBattles(battlesFile, isPending);
  const workers = new Set<Worker>();
  const startedAt = performance.now();
  let finished = 0;
  let stopping = false;
  let interrupted = false;

  const stop = () => {
    stopping = true;
    for (const worker of workers) worker.kill();
  };
  const interrupt = () => {
    interrupted = true;
    stop();
  };
  const reportProgress = () => {
    const speed = finished / ((performance.now() - startedAt) / 1000);
    console.error(`${finished}/${total} battles, ${speed.toFixed(1)} per second`);
  };
  const launch = async () => {
    const worker = startWorker([...program, 'worker', bridge, String(leafBudget), String(suite.battles)]);
    workers.add(worker);
    if ((await worker.nextLine()) === null && !stopping) throw new InputError('a worker process could not start');
    return worker;
  };
  const drive = async () => {
    let worker = await launch();
    while (!stopping) {
      const next = queue.next();
      if (next.done) {
        await worker.finish();
        return;
      }
      const job = next.value;
      let answer = await worker.ask(JSON.stringify(job));
      for (let attempt = 1; answer === null; attempt++) {
        if (stopping) return;
        console.error(`battle "${job.battle.id}": the worker process died (attempt ${attempt} of ${ATTEMPTS})`);
        workers.delete(worker);
        worker = await launch();
        if (attempt === ATTEMPTS) {
          const result = failedResult(job.battle, [`battle "${job.battle.id}": the worker process died`]);
          answer = `${JSON.stringify({ index: job.index, result })}\n`;
        } else {
          answer = await worker.ask(JSON.stringify(job));
        }
      }
      appendFileSync(descriptor, answer);
      finished++;
    }
  };

  console.error(`${total} battles to run, ${finishedBefore} already finished, ${jobs} processes`);
  const progress = setInterval(reportProgress, PROGRESS_INTERVAL_MS);
  process.on('SIGINT', interrupt);
  process.on('SIGTERM', interrupt);
  try {
    await Promise.all(Array.from({ length: jobs }, drive));
  } finally {
    clearInterval(progress);
    stop();
    process.off('SIGINT', interrupt);
    process.off('SIGTERM', interrupt);
    closeSync(descriptor);
  }
  reportProgress();
  return !interrupted;
}
