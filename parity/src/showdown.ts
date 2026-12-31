import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

export type Showdown = any;

interface Registered {
  sim: Showdown;
  commit: string;
  comparatorHash: string;
}

let registered: Registered | undefined;

const root = () => path.resolve(process.env.SHOWDOWN_ROOT ?? path.join(import.meta.dirname, '..', '.showdown'));

export function hashSources(directory: string): string {
  const hash = createHash('sha256');
  const names = readdirSync(directory).filter((name) => name.endsWith('.ts'));
  for (const name of names.sort()) {
    const text = readFileSync(path.join(directory, name), 'utf8').replaceAll('\r\n', '\n');
    hash.update(`${JSON.stringify([name, text])}\n`);
  }
  return hash.digest('hex');
}

export function registerShowdown(sim: Showdown, commit: string, comparatorHash: string): void {
  registered = { sim, commit, comparatorHash };
}

function loaded(): Registered {
  if (!registered) {
    const directory = root();
    const sim = createRequire(import.meta.url)(path.join(directory, 'dist', 'sim'));
    const commit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: directory, encoding: 'utf8' }).trim();
    registerShowdown(sim, commit, hashSources(import.meta.dirname));
  }
  return registered!;
}

export const showdown = (): Showdown => loaded().sim;

export const showdownCommit = (): string => loaded().commit;

export const comparatorHash = (): string => loaded().comparatorHash;
