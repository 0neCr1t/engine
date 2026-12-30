import { spawn } from 'node:child_process';
import { appendFileSync, closeSync, existsSync, fstatSync, ftruncateSync, mkdirSync, openSync, readSync } from 'node:fs';
import { availableParallelism, freemem } from 'node:os';
import { join, resolve } from 'node:path';
import { StringDecoder } from 'node:string_decoder';
import { hashSuite, parseJson } from './battles.ts';
import { InputError } from './types.ts';
import type { BattleInput } from './types.ts';
import { failedResult } from './worker.ts';
import type { BattleJob, StoredResult } from './worker.ts';

const RUN_FORMAT_VERSION = 1;
const WORKER_MEMORY_BYTES = 420 * 1024 ** 2;
const USABLE_MEMORY = 0.8;
const PROGRESS_INTERVAL_MS = 10_000;
const CHUNK_BYTES = 1024 ** 2;
const TAIL_BYTES = 64 * 1024;
const ATTEMPTS = 2;

export interface RunHeader {
  formatVersion: number;
  suiteHash: string;
  suiteBattles: number;
  showdownCommit: string;
  bridgeHash: string;
  leafBudget: number;
  shard: string;
}

export interface RunRequest {
  battles: BattleInput[];
  out: string;
  shard: { index: number; count: number };
  jobs?: number;
  resume: boolean;
  leafBudget: number;
  bridge: string;
  bridgeHash: string;
  showdownCommit: string;
  program: string[];
}

interface Worker {
  nextLine(): Promise<string | null>;
  ask(line: string): Promise<string | null>;
  finish(): void;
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

function* readChunks(file: string): Generator<string> {
  const descriptor = openSync(file, 'r');
  try {
    const decoder = new StringDecoder('utf8');
    const buffer = Buffer.alloc(CHUNK_BYTES);
    for (let size = readSync(descriptor, buffer); size > 0; size = readSync(descriptor, buffer)) {
      yield decoder.write(buffer.subarray(0, size));
    }
    yield decoder.end();
  } finally {
    closeSync(descriptor);
  }
}

function* completeLines(file: string): Generator<string> {
  let pending = '';
  for (const chunk of readChunks(file)) {
    const lines = (pending + chunk).split('\n');
    pending = lines.pop() ?? '';
    yield* lines;
  }
}

function* parsedLines(file: string): Generator<unknown, undefined> {
  let number = 0;
  for (const line of completeLines(file)) {
    number++;
    yield parseJson(line, `${file}: line ${number}`);
  }
}

export function openRun(directory: string): { header: RunHeader; results: Iterable<StoredResult> } {
  const file = resultsFile(directory);
  if (!existsSync(file)) throw new InputError(`${directory}: does not contain a run`);
  const lines = parsedLines(file);
  const header = lines.next().value as RunHeader | undefined;
  if (header?.formatVersion !== RUN_FORMAT_VERSION) {
    throw new InputError(`${directory}: the run does not have format version ${RUN_FORMAT_VERSION}`);
  }
  return { header, results: lines as Iterable<StoredResult> };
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

function openResults(request: RunRequest, header: RunHeader): { descriptor: number; done: Set<number> } {
  const { out, resume } = request;
  const file = resultsFile(out);
  const done = new Set<number>();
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
    for (const { index } of run.results) done.add(index);
    return { descriptor, done };
  } catch (error) {
    closeSync(descriptor);
    throw error;
  }
}

function findPendingJobs({ battles, shard }: RunRequest, done: Set<number>): BattleJob[] {
  return battles
    .map((battle, index) => ({ index, battle }))
    .filter(({ index }) => index % shard.count === shard.index - 1 && !done.has(index));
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
    },
    kill() {
      child.kill();
    },
  };
}

export async function runBattles(request: RunRequest): Promise<boolean> {
  const { battles, shard, leafBudget, program, bridge } = request;
  const { descriptor, done } = openResults(request, {
    formatVersion: RUN_FORMAT_VERSION,
    suiteHash: hashSuite(battles),
    suiteBattles: battles.length,
    showdownCommit: request.showdownCommit,
    bridgeHash: request.bridgeHash,
    leafBudget,
    shard: `${shard.index}/${shard.count}`,
  });
  const pending = findPendingJobs(request, done);
  const total = pending.length;
  const jobs = Math.min(total, request.jobs ?? automaticJobs(total, availableParallelism(), freemem()));
  const queue = pending.values();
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
    const worker = startWorker([...program, 'worker', bridge, String(leafBudget), String(battles.length)]);
    workers.add(worker);
    if ((await worker.nextLine()) === null && !stopping) throw new InputError('a worker process could not start');
    return worker;
  };
  const drive = async () => {
    let worker = await launch();
    while (!stopping) {
      const job = queue.next().value;
      if (job === undefined) {
        workers.delete(worker);
        worker.finish();
        return;
      }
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

  console.error(`${total} battles to run, ${done.size} already finished, ${jobs} processes`);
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
