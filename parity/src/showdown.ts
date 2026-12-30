import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import path from 'node:path';

export type Showdown = any;

let registered: { sim: Showdown; commit: string } | undefined;

const root = () => path.resolve(process.env.SHOWDOWN_ROOT ?? path.join(import.meta.dirname, '..', '.showdown'));

export function registerShowdown(sim: Showdown, commit: string): void {
  registered = { sim, commit };
}

function loaded(): { sim: Showdown; commit: string } {
  if (!registered) {
    const directory = root();
    const sim = createRequire(import.meta.url)(path.join(directory, 'dist', 'sim'));
    registerShowdown(sim, execFileSync('git', ['rev-parse', 'HEAD'], { cwd: directory, encoding: 'utf8' }).trim());
  }
  return registered!;
}

export const showdown = (): Showdown => loaded().sim;

export const showdownCommit = (): string => loaded().commit;
