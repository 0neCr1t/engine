import { execFileSync, execSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

const SHOWDOWN_REPOSITORY = 'https://github.com/smogon/pokemon-showdown.git';
const MARKER = path.join('.git', 'parity-setup');

function headOf(directory: string): string {
  return execFileSync('git', ['rev-parse', 'HEAD'], { cwd: directory, encoding: 'utf8' }).trim();
}

function download(commit: string, directory: string, repository: string): void {
  const git = (...args: string[]) => execFileSync('git', args, { cwd: directory, stdio: 'inherit' });
  git('init', '--quiet');
  git('fetch', '--quiet', '--depth', '1', repository, commit);
  git('checkout', '--quiet', '--detach', 'FETCH_HEAD');
  const head = headOf(directory);
  if (head !== commit) throw new Error(`the checkout is at ${head}, expected ${commit}`);
}

function replaceDirectory(target: string, replacement: string, previous: string): void {
  const isReplaced = existsSync(target);
  if (isReplaced) renameSync(target, previous);
  try {
    renameSync(replacement, target);
  } catch (error) {
    if (isReplaced) renameSync(previous, target);
    throw error;
  }
}

export function setupShowdown(commit: string, out: string, repository = SHOWDOWN_REPOSITORY): void {
  if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error('the commit must have 40 lowercase hexadecimal characters');
  if (existsSync(path.join(out, MARKER))) {
    if (headOf(out) === commit) return;
  } else if (existsSync(out) && readdirSync(out).length > 0) {
    throw new Error(`${out} is not empty and was not created by this command`);
  }

  mkdirSync(path.dirname(out), { recursive: true });
  const temporary = mkdtempSync(`${out}.setup-`);
  try {
    const checkout = path.join(temporary, 'checkout');
    mkdirSync(checkout);
    download(commit, checkout, repository);
    execSync('npm ci --ignore-scripts --no-audit --no-fund', { cwd: checkout, stdio: 'inherit' });
    execFileSync('node', ['build'], { cwd: checkout, stdio: 'inherit' });
    writeFileSync(path.join(checkout, MARKER), '');
    replaceDirectory(out, checkout, path.join(temporary, 'previous'));
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

function main(): void {
  const { values } = parseArgs({ options: { commit: { type: 'string' }, out: { type: 'string' } } });
  const parity = path.join(import.meta.dirname, '..');
  const commit = values.commit ?? readFileSync(path.join(parity, 'SHOWDOWN_COMMIT'), 'utf8').trim();
  const out = path.resolve(values.out ?? path.join(parity, '.showdown'));
  setupShowdown(commit, out);
  console.log(`Showdown ${commit} is ready in ${out}`);
}

if (import.meta.main) {
  try {
    main();
  } catch (error) {
    console.error((error as Error).message);
    process.exitCode = 1;
  }
}
