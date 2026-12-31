import { spawnSync } from 'node:child_process';
import { appendFileSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { formatBaseline, parseBaseline } from './baseline.ts';
import type { Baseline } from './baseline.ts';
import { InputError } from './types.ts';

export const UPDATE_BRANCH = 'automation/parity-showdown-update';
export const UPDATE_TITLE = 'chore: update the Pokémon Showdown commit of the parity check';

const SHOWDOWN_URL = 'https://github.com/smogon/pokemon-showdown';
const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '../..');
const COMMIT_FILE = 'SHOWDOWN_COMMIT';
const BASELINE_FILE = 'baseline.json';
const REPORT_FILE = 'report.md';
const MAX_BYTES: Record<string, number> = {
  [COMMIT_FILE]: 64,
  [BASELINE_FILE]: 5 * 1024 * 1024,
  [REPORT_FILE]: 30 * 1024,
};
const SIMULATOR_PATHS = [
  'sim',
  'data',
  'lib',
  'config/formats.ts',
  'build',
  'tools/build-utils.js',
  'tsconfig.json',
  'package.json',
  'package-lock.json',
  ':(exclude)data/text',
  ':(exclude)data/random-battles',
];
const LISTED_CASES = 5;
const ZERO_WIDTH_SPACE = '\u200b';
const BOT_IDENTITY = {
  GIT_AUTHOR_NAME: 'github-actions[bot]',
  GIT_AUTHOR_EMAIL: '41898282+github-actions[bot]@users.noreply.github.com',
  GIT_COMMITTER_NAME: 'github-actions[bot]',
  GIT_COMMITTER_EMAIL: '41898282+github-actions[bot]@users.noreply.github.com',
};
const PULL_REQUESTS_NOT_ALLOWED = `GitHub Actions is not allowed to create pull requests in this repository.
Enable Settings > Actions > General > Workflow permissions > "Allow GitHub Actions to create and approve pull requests" and run the workflow again.
The branch ${UPDATE_BRANCH} is already pushed; a pull request can also be opened from it by hand.`;

export interface CommandResult {
  status: number | null;
  stdout: string;
  stderr: string;
}

export interface IllegalBattle {
  id: string;
  reason: string;
}

export interface Update {
  commit: string;
  baseline: string;
  report: string;
}

export type RunTool = (script: string, args: string[], env?: Record<string, string>) => CommandResult;
export type RunGitHub = (args: string[], input?: string) => CommandResult;

interface CommandOptions {
  cwd?: string;
  env?: NodeJS.ProcessEnv;
  input?: string;
}

function runCommand(program: string, args: string[], options: CommandOptions = {}): CommandResult {
  const result = spawnSync(program, args, {
    cwd: options.cwd,
    env: options.env,
    input: options.input,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw new InputError(`cannot run ${program}: ${result.error.message}`);
  return result;
}

function expectSuccess(description: string, result: CommandResult, accepted = [0]): string {
  if (result.status === null || !accepted.includes(result.status)) {
    throw new InputError(`${description} failed with exit code ${result.status}\n${result.stderr.trim().slice(-4000)}`);
  }
  return result.stdout.trim();
}

function git(cwd: string, args: string[], options: Omit<CommandOptions, 'cwd'> = {}): string {
  return expectSuccess(`git ${args[0]}`, runCommand('git', args, { ...options, cwd }));
}

function isAncestor(cwd: string, ancestor: string, descendant: string): boolean {
  const result = runCommand('git', ['merge-base', '--is-ancestor', ancestor, descendant], { cwd });
  expectSuccess('git merge-base', result, [0, 1, 128]);
  return result.status === 0;
}

export function parseCommit(value: string): string {
  const commit = value.trim();
  if (!/^[0-9a-f]{40}$/.test(commit)) {
    throw new InputError(`not a commit of 40 lowercase hexadecimal characters: ${JSON.stringify(commit.slice(0, 80))}`);
  }
  return commit;
}

function withUpstreamHistory<T>(pinned: string, upstream: string, use: (repository: string) => T): T {
  const repository = mkdtempSync(path.join(tmpdir(), 'parity-upstream-'));
  try {
    git(repository, ['init', '--quiet', '--bare']);
    git(repository, ['fetch', '--quiet', '--no-tags', '--filter=blob:none', '--depth=1', upstream, pinned]);
    const pinnedTime = git(repository, ['show', '--no-patch', '--format=%ct', pinned]);
    git(repository, [
      'fetch',
      '--quiet',
      '--no-tags',
      '--filter=blob:none',
      `--shallow-since=${pinnedTime}`,
      upstream,
      'HEAD:refs/heads/upstream',
    ]);
    if (!isAncestor(repository, pinned, 'refs/heads/upstream')) {
      throw new InputError(`the pinned commit ${pinned} is not in the default branch of ${upstream}`);
    }
    return use(repository);
  } finally {
    rmSync(repository, { recursive: true, force: true, maxRetries: 3 });
  }
}

export function findCandidate(pinned: string, upstream = `${SHOWDOWN_URL}.git`): string | null {
  return withUpstreamHistory(pinned, upstream, (repository) => {
    const range = `${pinned}..refs/heads/upstream`;
    const candidate = git(repository, ['log', '-1', '--first-parent', '--format=%H', range, '--', ...SIMULATOR_PATHS]);
    return candidate === '' ? null : parseCommit(candidate);
  });
}

function casesOnlyIn(baseline: Baseline, other: Baseline): Map<string, string[]> {
  const difference = new Map<string, string[]>();
  for (const [name, signatures] of baseline.cases) {
    const others = other.cases.get(name) ?? [];
    for (const signature of signatures) {
      if (others.includes(signature)) continue;
      difference.set(signature, [...(difference.get(signature) ?? []), name]);
    }
  }
  return difference;
}

function describeCases(difference: Map<string, string[]>, describe: (signature: string) => string): string[] {
  if (difference.size === 0) return ['None.'];
  return [...difference].sort(([left], [right]) => (left < right ? -1 : 1)).flatMap(([signature, names]) => {
    const omitted = names.length > LISTED_CASES ? ` and ${names.length - LISTED_CASES} more` : '';
    return [`- ${signature}`, `  ${describe(signature)}; cases: ${names.slice(0, LISTED_CASES).join(', ')}${omitted}`];
  });
}

function limitLines(lines: string[], maxBytes: number): string {
  const notice = 'The rest of the report is omitted. The full list is the difference of parity/baseline.json.';
  const text = `${lines.join('\n')}\n`;
  if (Buffer.byteLength(text) <= maxBytes) return text;
  const kept: string[] = [];
  let bytes = Buffer.byteLength(notice) + 2;
  for (const line of lines) {
    bytes += Buffer.byteLength(line) + 1;
    if (bytes > maxBytes) break;
    kept.push(line);
  }
  return `${kept.join('\n')}\n\n${notice}\n`;
}

export function writeReport(before: Baseline, after: Baseline, illegal: IllegalBattle[]): string {
  const remaining = new Set([...after.cases.values()].flat());
  const lines = [
    '# Showdown parity update',
    '',
    `Pinned commit: ${before.showdownCommit}`,
    `New commit: ${after.showdownCommit}`,
    '',
    '## Battles that are no longer legal',
    '',
    ...(illegal.length === 0
      ? ['None.']
      : [
          'They are left out of both runs. Regenerate parity/suites/pr.json and the baseline before merging.',
          '',
          ...illegal.map(({ reason }) => `- ${reason}`),
        ]),
    '',
    '## Divergences that appear',
    '',
    ...describeCases(casesOnlyIn(after, before), (signature) =>
      before.signatures.has(signature) ? 'known signature' : 'new signature',
    ),
    '',
    '## Divergences that disappear',
    '',
    ...describeCases(casesOnlyIn(before, after), (signature) =>
      remaining.has(signature) ? 'other cases remain' : 'no case remains',
    ),
  ];
  return limitLines(lines, MAX_BYTES[REPORT_FILE]);
}

export function withoutRunnerControl(environment: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const isControl = (name: string) => /^(GITHUB_|ACTIONS_|NODE_OPTIONS$)/i.test(name);
  return Object.fromEntries(Object.entries(environment).filter(([name]) => !isControl(name)));
}

const runNodeTool: RunTool = (script, args, env) =>
  runCommand(process.execPath, [path.join(import.meta.dirname, script), ...args], {
    env: { ...withoutRunnerControl(process.env), ...env },
  });

function findIllegalBattles(
  battles: { id: string }[],
  workDirectory: string,
  validate: (file: string) => CommandResult,
): IllegalBattle[] {
  const file = path.join(workDirectory, 'battle.json');
  return battles.flatMap((battle) => {
    writeFileSync(file, JSON.stringify({ schemaVersion: 1, battles: [battle] }));
    const result = validate(file);
    expectSuccess(`validation of ${battle.id}`, result, [0, 2]);
    if (result.status === 0) return [];
    return [{ id: battle.id, reason: result.stderr.trim().replace(/\s+/g, ' ').slice(0, 300) }];
  });
}

export interface CompareRequest {
  commit: string;
  output: string;
  workDirectory: string;
  bridge: string;
  parityDirectory?: string;
}

export function compare(request: CompareRequest, runTool: RunTool = runNodeTool): void {
  const parityDirectory = request.parityDirectory ?? path.join(REPOSITORY_ROOT, 'parity');
  const commit = parseCommit(request.commit);
  const pinned = parseCommit(readFileSync(path.join(parityDirectory, COMMIT_FILE), 'utf8'));
  const { workDirectory, output } = request;
  mkdirSync(workDirectory, { recursive: true });
  mkdirSync(output);

  const prepare = (name: string, showdownCommit: string): string => {
    const directory = path.join(workDirectory, name);
    const args = ['--commit', showdownCommit, '--out', directory];
    expectSuccess(`setup of Showdown ${showdownCommit}`, runTool('setup.ts', args));
    return directory;
  };
  const pinnedShowdown = prepare('pinned', pinned);
  const newShowdown = prepare('candidate', commit);

  const fixedSuite = path.join(parityDirectory, 'suites', 'pr.json');
  const validate = (file: string) =>
    runTool('cli.ts', ['validate', '--battles', file], { SHOWDOWN_ROOT: newShowdown });
  let suite = fixedSuite;
  let illegal: IllegalBattle[] = [];
  const validation = validate(fixedSuite);
  expectSuccess('validation of the fixed suite', validation, [0, 2]);
  if (validation.status === 2) {
    const { battles } = JSON.parse(readFileSync(fixedSuite, 'utf8'));
    illegal = findIllegalBattles(battles, workDirectory, validate);
    const illegalIds = new Set(illegal.map(({ id }) => id));
    const legal = battles.filter(({ id }: { id: string }) => !illegalIds.has(id));
    if (illegal.length === 0 || legal.length === 0) {
      throw new InputError(`no battle of the fixed suite can be compared with ${commit}\n${validation.stderr.trim().slice(0, 4000)}`);
    }
    suite = path.join(workDirectory, 'legal.json');
    writeFileSync(suite, JSON.stringify({ schemaVersion: 1, battles: legal }));
  }

  const runWith = (name: string, showdown: string, showdownCommit: string): string => {
    const file = path.join(workDirectory, `${name}-${BASELINE_FILE}`);
    writeFileSync(file, readFileSync(path.join(parityDirectory, BASELINE_FILE)));
    const args = ['update-baseline', '--battles', suite, '--baseline', file, '--bridge', request.bridge];
    expectSuccess(`comparison with Showdown ${showdownCommit}`, runTool('cli.ts', args, { SHOWDOWN_ROOT: showdown }));
    const text = readFileSync(file, 'utf8');
    if (parseBaseline(text).showdownCommit !== showdownCommit) {
      throw new InputError(`the comparison did not use Showdown ${showdownCommit}`);
    }
    return text;
  };
  const before = runWith('pinned', pinnedShowdown, pinned);
  const after = runWith('candidate', newShowdown, commit);

  writeFileSync(path.join(output, COMMIT_FILE), `${commit}\n`);
  writeFileSync(path.join(output, BASELINE_FILE), after);
  writeFileSync(path.join(output, REPORT_FILE), writeReport(parseBaseline(before), parseBaseline(after), illegal));
}

export function readUpdate(directory: string): Update {
  if (!lstatSync(directory).isDirectory()) throw new InputError('the update is not a directory');
  const names = readdirSync(directory).sort();
  const expected = Object.keys(MAX_BYTES).sort();
  if (names.length !== expected.length || names.some((name, index) => name !== expected[index])) {
    throw new InputError(`the update must hold exactly ${expected.join(', ')}; found ${JSON.stringify(names.slice(0, 10)).slice(0, 500)}`);
  }
  const readText = (name: string): string => {
    const file = path.join(directory, name);
    const status = lstatSync(file);
    if (!status.isFile()) throw new InputError(`${name} is not a regular file`);
    if (status.size > MAX_BYTES[name]) throw new InputError(`${name} is larger than ${MAX_BYTES[name]} bytes`);
    return readFileSync(file, 'utf8');
  };
  const commit = parseCommit(readText(COMMIT_FILE));
  const baseline = parseBaseline(readText(BASELINE_FILE));
  if (baseline.showdownCommit !== commit) {
    throw new InputError(`${BASELINE_FILE} and ${COMMIT_FILE} name different commits`);
  }
  return { commit, baseline: formatBaseline(baseline), report: readText(REPORT_FILE) };
}

export function neutralizeMarkdown(markdown: string): string {
  const text = markdown
    .replace(/\r\n/g, '\n')
    .replace(/[^\P{C}\n]/gu, '?')
    .replace(/[@#]|:\/\/|GH-/gi, (match) => `${match[0]}${ZERO_WIDTH_SPACE}${match.slice(1)}`);
  const longestRun = Math.max(2, ...(text.match(/`+/g) ?? []).map((run) => run.length));
  const fence = '`'.repeat(longestRun + 1);
  return `${fence}text\n${text.trimEnd()}\n${fence}`;
}

function writeBody(pinned: string, update: Update): string {
  return `This automated pull request moves the parity check from Pokémon Showdown \`${pinned}\` to \`${update.commit}\` ([changes](${SHOWDOWN_URL}/compare/${pinned}...${update.commit})) and updates \`parity/baseline.json\`.

It was created with \`GITHUB_TOKEN\`, which does not start other workflows. Close and reopen it to run CI. Each run of the update replaces the content of this branch.

${neutralizeMarkdown(update.report)}
`;
}

function createCommit(root: string, parents: string[], base: string, update: Update): { commit: string; tree: string } {
  const temporary = mkdtempSync(path.join(tmpdir(), 'parity-index-'));
  const env = { ...process.env, ...BOT_IDENTITY, GIT_INDEX_FILE: path.join(temporary, 'index') };
  try {
    git(root, ['read-tree', base], { env });
    const files = [
      [COMMIT_FILE, `${update.commit}\n`],
      [BASELINE_FILE, update.baseline],
    ];
    for (const [name, content] of files) {
      const blob = git(root, ['hash-object', '-w', '--stdin'], { input: content });
      git(root, ['update-index', '--add', '--cacheinfo', `100644,${blob},parity/${name}`], { env });
    }
    const tree = git(root, ['write-tree'], { env });
    const parentArguments = parents.flatMap((parent) => ['-p', parent]);
    return { commit: git(root, ['commit-tree', tree, ...parentArguments, '-m', UPDATE_TITLE], { env }), tree };
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}

function pushBranch(root: string, update: Update, history: string): void {
  const compared = git(root, ['rev-parse', 'HEAD']);
  git(root, ['fetch', '--quiet', 'origin', 'refs/heads/main:refs/remotes/origin/main']);
  const base = git(root, ['rev-parse', 'refs/remotes/origin/main']);
  if (!isAncestor(root, compared, base)) throw new InputError('publish only runs from a commit that is in main');
  if (git(root, ['diff', '--name-only', compared, base, '--', 'parity', 'src', 'Cargo.toml']) !== '') {
    throw new InputError('parity/, src/ or Cargo.toml changed in main after this comparison; start a new run of the update');
  }
  const branch = `refs/heads/${UPDATE_BRANCH}`;
  const tip = git(root, ['ls-remote', 'origin', branch]).split('\t')[0];
  if (tip !== '') {
    git(root, ['fetch', '--quiet', 'origin', branch]);
    const published = parseCommit(git(root, ['show', `${tip}:parity/${COMMIT_FILE}`]));
    if (published !== update.commit && isAncestor(history, update.commit, published)) {
      throw new InputError(`${UPDATE_BRANCH} already has the newer Showdown commit ${published}`);
    }
  }
  const { commit, tree } = createCommit(root, tip === '' ? [base] : [tip, base], base, update);
  if (tip !== '' && git(root, ['rev-parse', `${tip}^{tree}`]) === tree && isAncestor(root, base, tip)) return;
  git(root, ['push', '--quiet', 'origin', `${commit}:${branch}`]);
}

export interface PublishRequest {
  commit: string;
  input: string;
  summary?: string;
  repository: string;
  dryRun: boolean;
  root?: string;
  upstream?: string;
}

export function publish(request: PublishRequest, runGitHub?: RunGitHub): string {
  const { repository, dryRun, root = REPOSITORY_ROOT, upstream } = request;
  if (!/^[A-Za-z0-9-]+\/[A-Za-z0-9._-]+$/.test(repository)) {
    throw new InputError('--repository or GITHUB_REPOSITORY must be <owner>/<name>');
  }
  const gitHub = runGitHub ?? ((args, input) => runCommand('gh', args, { cwd: root, input }));
  const update = readUpdate(request.input);
  if (update.commit !== parseCommit(request.commit)) {
    throw new InputError(`the update is for ${update.commit}, not for ${request.commit}`);
  }
  if (request.summary) appendFileSync(request.summary, `${neutralizeMarkdown(update.report)}\n`);
  const pinned = parseCommit(git(root, ['show', `HEAD:parity/${COMMIT_FILE}`]));
  if (update.commit === pinned) throw new InputError(`${pinned} is already the pinned commit`);
  withUpstreamHistory(pinned, upstream ?? `${SHOWDOWN_URL}.git`, (history) => {
    if (!isAncestor(history, pinned, update.commit) || !isAncestor(history, update.commit, 'refs/heads/upstream')) {
      throw new InputError(`${update.commit} is not in the default branch of Showdown after ${pinned}`);
    }
    if (!dryRun) pushBranch(root, update, history);
  });

  const pulls = `repos/${repository}/pulls`;
  const query = new URLSearchParams({ state: 'open', base: 'main', head: `${repository.split('/')[0]}:${UPDATE_BRANCH}` });
  const open = JSON.parse(expectSuccess('gh api', gitHub(['api', `${pulls}?${query}`]))) as {
    number: number;
    head: { repo: { full_name: string } | null };
  }[];
  const existing = open.find(({ head }) => head.repo?.full_name === repository);
  const body = writeBody(pinned, update);

  if (dryRun) {
    return [
      'Dry run: nothing is published.',
      `Branch: ${UPDATE_BRANCH}`,
      `Files: parity/${COMMIT_FILE}, parity/${BASELINE_FILE}`,
      existing ? `Pull request: update #${existing.number}` : 'Pull request: create',
      `Title: ${UPDATE_TITLE}`,
      '',
      body,
    ].join('\n');
  }

  if (existing) {
    const payload = JSON.stringify({ title: UPDATE_TITLE, body });
    const args = ['api', '--method', 'PATCH', `${pulls}/${existing.number}`, '--input', '-'];
    expectSuccess('gh api', gitHub(args, payload));
    return `Updated pull request #${existing.number}`;
  }
  const payload = JSON.stringify({ title: UPDATE_TITLE, head: UPDATE_BRANCH, base: 'main', body });
  const created = gitHub(['api', '--method', 'POST', pulls, '--input', '-'], payload);
  if (created.status !== 0 && /not permitted to create/i.test(created.stderr)) {
    throw new InputError(PULL_REQUESTS_NOT_ALLOWED);
  }
  return `Created pull request #${JSON.parse(expectSuccess('gh api', created)).number}`;
}

const USAGE = `Usage:
  update-showdown.ts check
  update-showdown.ts compare --commit <sha> --out <new directory> --work <directory> [--bridge <file>]
  update-showdown.ts publish --commit <sha> --input <directory> [--repository <owner>/<name>] [--summary <file>] [--dry-run]`;

function requireOption(value: string | undefined, name: string): string {
  if (!value) throw new InputError(`--${name} is required\n${USAGE}`);
  return value;
}

export function main(argv: string[]): void {
  const [command, ...args] = argv;
  if (command === 'check') {
    parseArgs({ args, options: {} });
    const pinned = parseCommit(readFileSync(path.join(REPOSITORY_ROOT, 'parity', COMMIT_FILE), 'utf8'));
    console.log(`candidate=${findCandidate(pinned) ?? ''}`);
  } else if (command === 'compare') {
    const { values } = parseArgs({
      args,
      options: { commit: { type: 'string' }, out: { type: 'string' }, work: { type: 'string' }, bridge: { type: 'string' } },
    });
    const executable = process.platform === 'win32' ? 'parity-bridge.exe' : 'parity-bridge';
    const defaultBridge = path.join(REPOSITORY_ROOT, 'parity/bridge/target/release', executable);
    compare({
      commit: requireOption(values.commit, 'commit'),
      output: path.resolve(requireOption(values.out, 'out')),
      workDirectory: path.resolve(requireOption(values.work, 'work')),
      bridge: path.resolve(values.bridge ?? process.env.PARITY_BRIDGE ?? defaultBridge),
    });
  } else if (command === 'publish') {
    const { values } = parseArgs({
      args,
      options: {
        commit: { type: 'string' },
        input: { type: 'string' },
        repository: { type: 'string' },
        summary: { type: 'string' },
        'dry-run': { type: 'boolean', default: false },
      },
    });
    const message = publish({
      commit: requireOption(values.commit, 'commit'),
      summary: values.summary,
      input: requireOption(values.input, 'input'),
      repository: requireOption(values.repository ?? process.env.GITHUB_REPOSITORY, 'repository'),
      dryRun: values['dry-run'],
    });
    console.log(message);
  } else {
    throw new InputError(USAGE);
  }
}

function isExpectedError(error: unknown): error is Error {
  return error instanceof InputError || (error instanceof Error && 'code' in error);
}

if (import.meta.main) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    if (!isExpectedError(error)) throw error;
    console.error(error.message);
    process.exitCode = 2;
  }
}
