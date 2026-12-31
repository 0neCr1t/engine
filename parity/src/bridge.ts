import { spawn, type ChildProcessByStdio } from 'node:child_process';
import { once } from 'node:events';
import type { Readable, Writable } from 'node:stream';
import type { EngineAnswer, EngineBridge } from './types.ts';

const PROTOCOL = 1;
const DEFAULT_TIMEOUT_MS = 120_000;
const TOO_MUCH_WORK_EXIT_CODE = 3;

type Failure = Exclude<EngineAnswer, { kind: 'ok' }>;

interface Request {
  id: string;
  line: string;
  resolve(answer: EngineAnswer): void;
  reject(error: Error): void;
}

function isTextList(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string');
}

function isPair<T>(value: unknown, isItem: (item: unknown) => item is T): value is [T, T] {
  return Array.isArray(value) && value.length === 2 && value.every(isItem);
}

function isBoolean(value: unknown): value is boolean {
  return typeof value === 'boolean';
}

function isBranch(value: unknown): value is [number, string] {
  return Array.isArray(value) && value.length === 2 && Number.isFinite(value[0]) && typeof value[1] === 'string';
}

function parseObject(line: string): Record<string, unknown> | undefined {
  try {
    const value: unknown = JSON.parse(line);
    return typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : undefined;
  } catch {
    return undefined;
  }
}

function parseAnswer(line: string, id: string): EngineAnswer | undefined {
  const answer = parseObject(line);
  if (answer?.id !== id) return undefined;
  if (typeof answer.error === 'string') return { kind: 'error', message: answer.error };
  if (typeof answer.panic === 'string') return { kind: 'panic', message: answer.panic };
  const { options, legal, restored, branches } = answer;
  if (!isPair(options, isTextList) || !isPair(legal, isBoolean) || !isBoolean(restored)) return undefined;
  if (!Array.isArray(branches) || !branches.every(isBranch)) return undefined;
  return { kind: 'ok', options, legal, restored, branches };
}

function launch(executable: string): ChildProcessByStdio<Writable, Readable, null> {
  const [command, args] = executable.endsWith('.ts') ? ['node', [executable]] : [executable, []];
  return spawn(command, args, { stdio: ['pipe', 'pipe', 'ignore'], windowsHide: true });
}

class ProcessBridge implements EngineBridge {
  private readonly executable: string;
  private readonly timeoutMs: number;
  private child: ReturnType<typeof launch> | undefined;
  private timer: NodeJS.Timeout | undefined;
  private failure: Failure | undefined;
  private pending: Request[] = [];
  private nextId = 1;
  private ready = false;
  private closed = false;

  constructor(executable: string, timeoutMs: number) {
    this.executable = executable;
    this.timeoutMs = timeoutMs;
  }

  async open(): Promise<void> {
    await this.connect();
    this.ready = true;
    for (const request of this.pending) this.child?.stdin.write(request.line);
    this.watch();
  }

  ask(state: string, actionOne: string, actionTwo: string, branchOnDamage: boolean): Promise<EngineAnswer> {
    const fields = [state, actionOne, actionTwo];
    if (this.closed) return Promise.reject(new Error('the engine bridge is closed'));
    if (fields.some((field) => /[\t\r\n]/.test(field))) {
      return Promise.reject(new Error('a field of an engine request contains a tab or a line break'));
    }
    return new Promise((resolve, reject) => {
      const id = String(this.nextId++);
      const line = `${[id, ...fields, branchOnDamage ? '1' : '0'].join('\t')}\n`;
      this.pending.push({ id, line, resolve, reject });
      if (!this.child) this.reopen();
      if (!this.ready) return;
      this.child?.stdin.write(line);
      if (this.pending.length === 1) this.watch();
    });
  }

  async close(): Promise<void> {
    this.closed = true;
    this.rejectPending(new Error('the engine bridge is closed'));
    if (!this.child) return;
    const ended = once(this.child, 'close');
    this.child.kill('SIGKILL');
    await ended;
  }

  private connect(): Promise<void> {
    return new Promise((resolve, reject) => {
      const child = launch(this.executable);
      let greeted = false;
      let partial = '';
      this.child = child;
      this.failure = undefined;
      this.watch(true);
      child.stdin.on('error', () => {});
      child.stdout.setEncoding('utf8');
      child.stdout.on('data', (chunk: string) => {
        const lines = (partial + chunk).split('\n');
        partial = lines.pop() ?? '';
        for (const line of lines) {
          if (this.failure) return;
          if (greeted) {
            this.receive(line);
          } else if (parseObject(line)?.protocol === PROTOCOL) {
            greeted = true;
            resolve();
          } else {
            this.stop({ kind: 'crash', message: `it does not speak protocol ${PROTOCOL}` });
          }
        }
      });
      const end = (failure: Failure): void => {
        if (this.child !== child) return;
        clearTimeout(this.timer);
        this.child = undefined;
        this.ready = false;
        if (greeted) this.settleFirst(failure);
        else reject(new Error(`cannot start the engine bridge: ${failure.message}`));
      };
      const crash = (message: string): void => end(this.failure ?? { kind: 'crash', message });
      child.on('error', (error) => crash(error.message));
      child.on('close', (code, signal) => {
        if (code === TOO_MUCH_WORK_EXIT_CODE) end({ kind: 'timeout', message: 'too many branches' });
        else crash(signal ? `ended by signal ${signal}` : `ended with exit code ${code}`);
      });
    });
  }

  private reopen(): void {
    this.open().catch((error: Error) => this.rejectPending(error));
  }

  private receive(line: string): void {
    const answer = this.pending[0] && parseAnswer(line, this.pending[0].id);
    if (!answer) {
      this.stop({ kind: 'crash', message: 'sent an unreadable answer' });
      return;
    }
    this.pending.shift()?.resolve(answer);
    this.watch();
  }

  private settleFirst(failure: Failure): void {
    this.pending.shift()?.resolve(failure);
    if (this.pending.length > 0) this.reopen();
  }

  private stop(failure: Failure): void {
    this.failure ??= failure;
    this.child?.kill('SIGKILL');
  }

  private watch(starting = false): void {
    clearTimeout(this.timer);
    if (!starting && this.pending.length === 0) return;
    this.timer = setTimeout(
      () => this.stop({ kind: 'timeout', message: `no answer in ${this.timeoutMs} ms` }),
      this.timeoutMs,
    );
  }

  private rejectPending(error: Error): void {
    for (const request of this.pending.splice(0)) request.reject(error);
  }
}

export async function startBridge(executable: string, timeoutMs = DEFAULT_TIMEOUT_MS): Promise<EngineBridge> {
  const bridge = new ProcessBridge(executable, timeoutMs);
  await bridge.open();
  return bridge;
}
