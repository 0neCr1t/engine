import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { hashSources } from './showdown.ts';

export function checkBunVersion(actual: string, pinned: string): void {
  if (actual.trim() !== pinned.trim()) {
    throw new Error(`Bun is ${actual.trim()}, but parity/BUN_VERSION asks for ${pinned.trim()}`);
  }
}

export function checkoutCommit(directory: string): string {
  const git = (...args: string[]) => execFileSync('git', args, { cwd: directory, encoding: 'utf8' }).trim();
  if (git('rev-parse', '--show-prefix') !== '') throw new Error(`${directory} is not the root of a Git checkout`);
  const commit = git('rev-parse', 'HEAD');
  if (!/^[0-9a-f]{40}$/.test(commit)) throw new Error(`${directory} is at ${commit}, which is not a 40-character commit`);
  if (git('status', '--porcelain', '--untracked-files=no') !== '') {
    throw new Error(`${directory} has modified tracked files`);
  }
  return commit;
}

export function compile(sim: string, commit: string, sources: string, out: string): void {
  const temporary = mkdtempSync(path.join(tmpdir(), 'parity-build-'));
  try {
    const entry = path.join(temporary, 'parity.ts');
    writeFileSync(
      entry,
      `import * as sim from ${JSON.stringify(sim)};
import { registerShowdown } from ${JSON.stringify(path.join(sources, 'showdown.ts'))};
import { main } from ${JSON.stringify(path.join(sources, 'cli.ts'))};

registerShowdown(sim, ${JSON.stringify(commit)}, ${JSON.stringify(hashSources(sources))});
process.exitCode = await main(process.argv.slice(2));
`,
    );
    mkdirSync(path.dirname(out), { recursive: true });
    execFileSync('bun', ['compile', '--no-script', entry, '--outfile', out], { cwd: temporary, stdio: 'inherit' });
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

function main(): void {
  const { values } = parseArgs({ options: { showdown: { type: 'string' }, out: { type: 'string' } } });
  const parity = path.join(import.meta.dirname, '..');
  const executable = process.platform === 'win32' ? 'parity.exe' : 'parity';
  const out = path.resolve(values.out ?? path.join(parity, 'dist', executable));
  const showdown = path.resolve(values.showdown ?? path.join(parity, '.showdown'));
  const sim = path.join(showdown, 'sim', 'index.ts');
  if (!existsSync(sim)) throw new Error(`${showdown} is not a Showdown checkout: run setup.ts first`);
  const commit = checkoutCommit(showdown);
  checkBunVersion(
    execFileSync('bun', ['--version'], { encoding: 'utf8' }),
    readFileSync(path.join(parity, 'BUN_VERSION'), 'utf8'),
  );
  compile(sim, commit, import.meta.dirname, out);
  console.log(`Built ${out} with Showdown ${commit}`);
}

if (import.meta.main) {
  try {
    main();
  } catch (error) {
    console.error((error as Error).message);
    process.exitCode = 1;
  }
}
