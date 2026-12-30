import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { setupShowdown } from '../src/setup.ts';
import { git } from './support/git.ts';

const timeout = 60_000;
const script = fileURLToPath(new URL('../src/setup.ts', import.meta.url));
const root = mkdtempSync(path.join(tmpdir(), 'parity-setup-'));
const repository = path.join(root, 'repository');
const manifest = { name: 'fake-showdown', version: '1.0.0' };

mkdirSync(repository);
git(repository, 'init', '--quiet');
const first = commit('one');
const second = commit('two');

after(() => rmSync(root, { recursive: true, force: true }));

function commit(version: string): string {
  writeFileSync(path.join(repository, 'package.json'), JSON.stringify(manifest));
  writeFileSync(
    path.join(repository, 'package-lock.json'),
    JSON.stringify({ ...manifest, lockfileVersion: 3, packages: { '': manifest } }),
  );
  writeFileSync(path.join(repository, 'build'), `require('node:fs').appendFileSync('built', '${version}');`);
  git(repository, 'add', '.');
  git(repository, 'commit', '--quiet', '-m', version);
  return git(repository, 'rev-parse', 'HEAD');
}

function builtVersion(directory: string): string {
  return readFileSync(path.join(directory, 'built'), 'utf8');
}

function siblingsOf(directory: string): string[] {
  const name = path.basename(directory);
  return readdirSync(path.dirname(directory)).filter((entry) => entry.startsWith(`${name}.`)).sort();
}

test('installs the exact commit once and replaces it when the commit changes', { timeout }, () => {
  const out = path.join(root, 'exact');

  setupShowdown(first, out, repository);
  setupShowdown(first, out, repository);
  const afterFirst = builtVersion(out);
  setupShowdown(second, out, repository);

  assert.equal(afterFirst, 'one');
  assert.equal(builtVersion(out), 'two');
  assert.deepEqual(siblingsOf(out), []);
});

test('keeps the folders beside the checkout that it did not create', { timeout }, () => {
  const out = path.join(root, 'beside');
  const foreign = ['partial', 'previous', 'setup-abc123'].map((suffix) => `${out}.${suffix}`);
  for (const folder of foreign) {
    mkdirSync(folder);
    writeFileSync(path.join(folder, 'work.txt'), 'mine');
  }

  setupShowdown(first, out, repository);
  setupShowdown(second, out, repository);

  assert.equal(builtVersion(out), 'two');
  assert.deepEqual(siblingsOf(out), foreign.map((folder) => path.basename(folder)));
  for (const folder of foreign) assert.equal(readFileSync(path.join(folder, 'work.txt'), 'utf8'), 'mine');
});

test('a failed run keeps the previous checkout', { timeout }, () => {
  const out = path.join(root, 'kept');
  setupShowdown(first, out, repository);

  assert.throws(() => setupShowdown('0'.repeat(40), out, repository), /git fetch/);

  assert.equal(builtVersion(out), 'one');
  assert.deepEqual(siblingsOf(out), []);
});

test('does not replace a folder that it did not create', () => {
  const out = path.join(root, 'foreign');
  mkdirSync(out);
  writeFileSync(path.join(out, 'work.txt'), 'mine');

  assert.throws(() => setupShowdown(first, out, repository), /was not created by this command/);

  assert.equal(readFileSync(path.join(out, 'work.txt'), 'utf8'), 'mine');
});

test('rejects invalid arguments without a stack trace', () => {
  const cases = [
    ['--commit', 'main'],
    ['--commit', `${first} & echo injected`],
    ['--commit', first.slice(1)],
    ['--unknown'],
  ];

  for (const args of cases) {
    const result = spawnSync('node', [script, ...args, '--out', path.join(root, 'invalid')], { encoding: 'utf8' });

    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    assert.doesNotMatch(result.stderr, /\n\s+at /);
  }
  assert.equal(existsSync(path.join(root, 'invalid')), false);
});
