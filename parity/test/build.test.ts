import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { checkBunVersion, checkoutCommit, compile } from '../src/build.ts';
import { git } from './support/git.ts';

const root = mkdtempSync(path.join(tmpdir(), 'parity-build-test-'));

after(() => rmSync(root, { recursive: true, force: true }));

test('accepts only the pinned Bun version', () => {
  checkBunVersion('1.5.0\n', '1.5.0\r\n');

  assert.throws(() => checkBunVersion('1.5.1\n', '1.5.0\n'), /Bun is 1\.5\.1, but parity\/BUN_VERSION asks for 1\.5\.0/);
});

test('fails without a Showdown checkout and without a stack trace', () => {
  const script = fileURLToPath(new URL('../src/build.ts', import.meta.url));

  const result = spawnSync('node', [script, '--showdown', root], { encoding: 'utf8' });

  assert.equal(result.status, 1);
  assert.match(result.stderr, /is not a Showdown checkout/);
  assert.doesNotMatch(result.stderr, /\n\s+at /);
});

test('reads the commit of an unmodified checkout only', () => {
  const checkout = path.join(root, 'checkout');
  const tracked = path.join(checkout, 'sim', 'index.ts');
  mkdirSync(path.dirname(tracked), { recursive: true });
  writeFileSync(tracked, 'one');
  git(checkout, 'init', '--quiet');
  git(checkout, 'add', '.');
  git(checkout, 'commit', '--quiet', '-m', 'one');
  writeFileSync(path.join(checkout, 'untracked.txt'), 'build output');

  const commit = checkoutCommit(checkout);

  assert.equal(commit, git(checkout, 'rev-parse', 'HEAD'));
  assert.throws(() => checkoutCommit(path.dirname(tracked)), /is not the root of a Git checkout/);
  writeFileSync(tracked, 'changed');
  assert.throws(() => checkoutCommit(checkout), /has modified tracked files/);
});

test('the executable runs after its sources are gone', { timeout: 120_000 }, () => {
  const sources = path.join(root, 'source folder');
  const moved = path.join(root, 'moved');
  const name = process.platform === 'win32' ? 'parity.exe' : 'parity';
  mkdirSync(sources);
  mkdirSync(moved);
  writeFileSync(path.join(sources, 'index.ts'), "export const name = 'simulator';\n");
  writeFileSync(
    path.join(sources, 'showdown.ts'),
    'export let registered: any[];\nexport function registerShowdown(...args: any[]): void {\n  registered = args;\n}\n',
  );
  writeFileSync(
    path.join(sources, 'cli.ts'),
    "import { registered } from './showdown.ts';\nexport async function main(argv: string[]): Promise<number> {\n  console.log(registered[0].name, registered[1], argv.join());\n  return 3;\n}\n",
  );

  compile(path.join(sources, 'index.ts'), 'a'.repeat(40), sources, path.join(root, 'out', name));
  renameSync(path.join(root, 'out', name), path.join(moved, name));
  rmSync(sources, { recursive: true });
  const result = spawnSync(path.join(moved, name), ['one', 'two'], { cwd: moved, encoding: 'utf8' });

  assert.equal(result.stdout, `simulator ${'a'.repeat(40)} one,two\n`);
  assert.equal(result.status, 3);
});
