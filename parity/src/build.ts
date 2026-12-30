import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';

export function checkBunVersion(actual: string, pinned: string): void {
  if (actual.trim() !== pinned.trim()) {
    throw new Error(`Bun is ${actual.trim()}, but parity/BUN_VERSION asks for ${pinned.trim()}`);
  }
}

export function compile(sim: string, sources: string, out: string): void {
  const temporary = mkdtempSync(path.join(tmpdir(), 'parity-build-'));
  try {
    const entry = path.join(temporary, 'parity.ts');
    writeFileSync(
      entry,
      `import * as sim from ${JSON.stringify(sim)};
import { registerShowdown } from ${JSON.stringify(path.join(sources, 'showdown.ts'))};
import { main } from ${JSON.stringify(path.join(sources, 'cli.ts'))};

registerShowdown(sim);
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
  checkBunVersion(
    execFileSync('bun', ['--version'], { encoding: 'utf8' }),
    readFileSync(path.join(parity, 'BUN_VERSION'), 'utf8'),
  );
  compile(sim, import.meta.dirname, out);
  console.log(`Built ${out}`);
}

if (import.meta.main) {
  try {
    main();
  } catch (error) {
    console.error((error as Error).message);
    process.exitCode = 1;
  }
}
