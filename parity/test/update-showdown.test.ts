import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, beforeEach, test } from 'node:test';
import { pathToFileURL } from 'node:url';
import { formatBaseline } from '../src/baseline.ts';
import type { Baseline } from '../src/baseline.ts';
import {
  compare,
  findCandidate,
  neutralizeMarkdown,
  parseCommit,
  publish,
  readUpdate,
  UPDATE_BRANCH,
  UPDATE_TITLE,
  withoutRunnerControl,
  writeReport,
  type CommandResult,
  type RunGitHub,
  type RunTool,
} from '../src/update-showdown.ts';
import { git } from './support/git.ts';

const SCRIPT = path.join(import.meta.dirname, '../src/update-showdown.ts');
const REPOSITORY = 'example/engine';
const OK: CommandResult = { status: 0, stdout: '', stderr: '' };
const timeout = 120_000;

const sandbox = mkdtempSync(path.join(tmpdir(), 'parity-update-test-'));
let directory = '';
let counter = 0;

beforeEach(() => {
  counter += 1;
  directory = path.join(sandbox, String(counter));
  mkdirSync(directory);
});

after(() => rmSync(sandbox, { recursive: true, force: true, maxRetries: 3 }));

function commitFile(repository: string, file: string, content: string): string {
  const target = path.join(repository, file);
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, content);
  git(repository, 'add', '--all');
  git(repository, 'commit', '--quiet', '--message', `change ${file}`);
  return git(repository, 'rev-parse', 'HEAD');
}

function createRepository(name: string): string {
  const repository = path.join(directory, name);
  mkdirSync(repository);
  git(repository, 'init', '--quiet', '--initial-branch=main');
  return repository;
}

function baselineOf(showdownCommit: string, cases: Record<string, string[]> = {}): Baseline {
  const signatures = new Map(Object.values(cases).flat().map((signature) => [signature, { issue: null }]));
  return { showdownCommit, suiteHash: 'a'.repeat(64), signatures, cases: new Map(Object.entries(cases)) };
}

function writeUpdate(commit: string, report = '# Report\n'): string {
  const input = path.join(directory, 'update');
  mkdirSync(input);
  writeFileSync(path.join(input, 'SHOWDOWN_COMMIT'), `${commit}\n`);
  writeFileSync(path.join(input, 'baseline.json'), formatBaseline(baselineOf(commit)));
  writeFileSync(path.join(input, 'report.md'), report);
  return input;
}

function createPublishFixture() {
  const showdown = createRepository('showdown');
  const pinned = commitFile(showdown, 'sim/battle.ts', 'one');
  const candidate = commitFile(showdown, 'sim/battle.ts', 'two');

  const remote = path.join(directory, 'remote.git');
  mkdirSync(remote);
  git(remote, 'init', '--quiet', '--bare', '--initial-branch=main');
  const root = createRepository('engine');
  commitFile(root, 'parity/SHOWDOWN_COMMIT', `${pinned}\n`);
  commitFile(root, 'parity/baseline.json', formatBaseline(baselineOf(pinned)));
  git(root, 'remote', 'add', 'origin', remote);
  git(root, 'push', '--quiet', 'origin', 'main');

  const request = {
    commit: candidate,
    input: writeUpdate(candidate),
    repository: REPOSITORY,
    dryRun: false,
    root,
    upstream: pathToFileURL(showdown).href,
  };
  return { showdown, pinned, candidate, remote, root, request };
}

function fakeGitHub(open: unknown[], created: CommandResult = { ...OK, stdout: '{"number":7}' }) {
  const calls: { args: string[]; payload: Record<string, string> | null }[] = [];
  const run: RunGitHub = (args, input) => {
    calls.push({ args, payload: input === undefined ? null : JSON.parse(input) });
    if (args.includes('POST')) return created;
    return args.includes('PATCH') ? OK : { ...OK, stdout: JSON.stringify(open) };
  };
  return { calls, run };
}

function remoteBranches(remote: string): string[] {
  return git(remote, 'for-each-ref', '--format=%(refname:short)').split('\n');
}

test('parseCommit accepts only a full lowercase hash', () => {
  assert.equal(parseCommit(`${'a1'.repeat(20)}\r\n`), 'a1'.repeat(20));

  for (const value of ['', 'main', 'a'.repeat(39), 'a'.repeat(41), 'A'.repeat(40), `--${'a'.repeat(38)}`, '../../etc/passwd']) {
    assert.throws(() => parseCommit(value), /40 lowercase hexadecimal/);
  }
});

test('the command line rejects invalid arguments without a stack trace', { timeout }, () => {
  const commit = 'a'.repeat(40);
  const commands = [
    [],
    ['merge'],
    ['check', '--unknown'],
    ['compare', '--commit', 'main', '--out', path.join(directory, 'out'), '--work', path.join(directory, 'work')],
    ['compare', '--out', path.join(directory, 'out')],
    ['publish', '--input', directory, '--repository', REPOSITORY, '--dry-run'],
    ['publish', '--commit', commit, '--input', directory, '--repository', 'not a repository', '--dry-run'],
    ['publish', '--commit', commit, '--input', path.join(directory, 'missing'), '--repository', REPOSITORY, '--dry-run'],
  ];

  for (const args of commands) {
    const result = spawnSync(process.execPath, [SCRIPT, ...args], { encoding: 'utf8' });

    assert.equal(result.status, 2, args.join(' '));
    assert.notEqual(result.stderr, '');
    assert.doesNotMatch(result.stderr, /\n\s+at /);
  }
});

test('findCandidate returns the latest commit that changes the simulator', { timeout }, () => {
  const showdown = createRepository('showdown');
  const pinned = commitFile(showdown, 'sim/battle.ts', 'one');
  const upstream = pathToFileURL(showdown).href;
  assert.equal(findCandidate(pinned, upstream), null);

  commitFile(showdown, 'server/chat.ts', 'one');
  commitFile(showdown, 'data/text/moves.ts', 'one');
  commitFile(showdown, 'data/random-battles/gen9/sets.json', '{}');
  assert.equal(findCandidate(pinned, upstream), null);

  commitFile(showdown, 'sim/battle.ts', 'two');
  const expected = commitFile(showdown, 'data/mods/champions/moves.ts', 'one');
  commitFile(showdown, 'server/chat.ts', 'two');
  assert.equal(findCandidate(pinned, upstream), expected);
});

test('findCandidate rejects a pinned commit outside the default branch', { timeout }, () => {
  const showdown = createRepository('showdown');
  commitFile(showdown, 'sim/battle.ts', 'one');
  git(showdown, 'switch', '--quiet', '--create', 'other');
  const other = commitFile(showdown, 'sim/battle.ts', 'other');
  git(showdown, 'switch', '--quiet', 'main');
  commitFile(showdown, 'sim/battle.ts', 'two');

  assert.throws(() => findCandidate(other, pathToFileURL(showdown).href), /not in the default branch/);
});

test('compare writes the new commit, its baseline and the differences', () => {
  const pinned = '1'.repeat(40);
  const candidate = '2'.repeat(40);
  const parityDirectory = path.join(directory, 'parity');
  const suite = JSON.stringify({ schemaVersion: 1, battles: [{ id: 'one' }, { id: 'two' }, { id: 'three' }] });
  mkdirSync(path.join(parityDirectory, 'suites'), { recursive: true });
  writeFileSync(path.join(parityDirectory, 'SHOWDOWN_COMMIT'), `${pinned}\r\n`);
  writeFileSync(path.join(parityDirectory, 'baseline.json'), formatBaseline(baselineOf(pinned)));
  writeFileSync(path.join(parityDirectory, 'suites/pr.json'), suite);
  const workDirectory = path.join(directory, 'work');
  const results: Record<string, Baseline> = {
    pinned: baselineOf(pinned, { 'one#1': ['outcome: gone'], 'two#1': ['outcome: stays', 'outcome: moves'] }),
    candidate: baselineOf(candidate, { 'one#2': ['outcome: moves', 'outcome: new'], 'two#1': ['outcome: stays'] }),
  };
  const comparedBattles: string[][] = [];
  const runTool: RunTool = (script, args, env) => {
    if (script === 'setup.ts') return OK;
    const option = (name: string) => args[args.indexOf(name) + 1];
    const { battles } = JSON.parse(readFileSync(option('--battles'), 'utf8'));
    if (args[0] === 'validate') {
      const isIllegal = battles.some(({ id }: { id: string }) => id === 'three');
      return isIllegal ? { ...OK, status: 2, stderr: 'battle "three": teams[0]:\n  Garchomp is banned\n' } : OK;
    }
    comparedBattles.push(battles.map(({ id }: { id: string }) => id));
    writeFileSync(option('--baseline'), formatBaseline(results[path.basename(env?.SHOWDOWN_ROOT ?? '')]));
    return OK;
  };
  const output = path.join(directory, 'output');

  compare({ commit: candidate, output, workDirectory, bridge: 'bridge', parityDirectory }, runTool);

  const update = readUpdate(output);
  assert.equal(update.commit, candidate);
  assert.equal(update.baseline, formatBaseline(results.candidate));
  assert.deepEqual(comparedBattles, [['one', 'two'], ['one', 'two']]);
  assert.match(update.report, /- battle "three": teams\[0\]: Garchomp is banned/);
  assert.match(update.report, /appear\n\n- outcome: moves\n  known signature; cases: one#2\n- outcome: new\n  new signature; cases: one#2/);
  assert.match(update.report, /disappear\n\n- outcome: gone\n  no case remains; cases: one#1\n- outcome: moves\n  other cases remain; cases: two#1/);
  assert.doesNotMatch(update.report, /stays/);
  assert.equal(readFileSync(path.join(parityDirectory, 'suites/pr.json'), 'utf8'), suite);
  assert.equal(readFileSync(path.join(parityDirectory, 'SHOWDOWN_COMMIT'), 'utf8'), `${pinned}\r\n`);
});

test('compare stops when the comparator fails', () => {
  const parityDirectory = path.join(directory, 'parity');
  mkdirSync(path.join(parityDirectory, 'suites'), { recursive: true });
  writeFileSync(path.join(parityDirectory, 'SHOWDOWN_COMMIT'), '1'.repeat(40));
  writeFileSync(path.join(parityDirectory, 'baseline.json'), formatBaseline(baselineOf('1'.repeat(40))));
  writeFileSync(path.join(parityDirectory, 'suites/pr.json'), '{"schemaVersion":1,"battles":[{"id":"one"}]}');
  const request = {
    commit: '2'.repeat(40),
    output: path.join(directory, 'output'),
    workDirectory: path.join(directory, 'work'),
    bridge: 'bridge',
    parityDirectory,
  };
  const runTool: RunTool = (_script, args) =>
    args[0] === 'update-baseline' ? { ...OK, status: 2, stderr: 'rejected choice' } : OK;

  assert.throws(() => compare(request, runTool), /exit code 2\nrejected choice/);
});

test('writeReport stays under the size that publish accepts', () => {
  const cases = Object.fromEntries(
    Array.from({ length: 900 }, (_, index) => [`battle-${index}#1`, [`outcome: ${index} ${'x'.repeat(100)}`]]),
  );

  const report = writeReport(baselineOf('1'.repeat(40)), baselineOf('2'.repeat(40), cases), []);

  assert.ok(Buffer.byteLength(report) <= 30 * 1024);
  assert.match(report, /The rest of the report is omitted/);
});

test('readUpdate rejects a manipulated artifact', () => {
  const commit = '2'.repeat(40);
  const manipulations: [RegExp, (input: string) => void][] = [
    [/exactly/, (input) => writeFileSync(path.join(input, 'run.sh'), 'exit')],
    [/exactly/, (input) => rmSync(path.join(input, 'report.md'))],
    [/exactly/, (input) => mkdirSync(path.join(input, '.github/workflows'), { recursive: true })],
    [/40 lowercase/, (input) => writeFileSync(path.join(input, 'SHOWDOWN_COMMIT'), '../../../etc/passwd')],
    [/different commits/, (input) => writeFileSync(path.join(input, 'SHOWDOWN_COMMIT'), '3'.repeat(40))],
    [/larger than/, (input) => writeFileSync(path.join(input, 'report.md'), 'x'.repeat(30 * 1024 + 1))],
    [/larger than/, (input) => writeFileSync(path.join(input, 'baseline.json'), ' '.repeat(5 * 1024 * 1024 + 1))],
    [
      /not a regular file/,
      (input) => {
        rmSync(path.join(input, 'report.md'));
        mkdirSync(path.join(input, 'report.md'));
      },
    ],
  ];

  for (const [expected, manipulate] of manipulations) {
    const input = writeUpdate(commit);
    manipulate(input);
    assert.throws(() => readUpdate(input), expected);
    rmSync(input, { recursive: true });
  }
});

test('readUpdate rejects symbolic links', () => {
  const input = writeUpdate('2'.repeat(40));
  const secret = path.join(directory, 'secret');
  writeFileSync(secret, 'secret');
  rmSync(path.join(input, 'report.md'));
  symlinkSync(secret, path.join(input, 'report.md'), 'junction');

  assert.throws(() => readUpdate(input), /not a regular file/);
});

test('neutralizeMarkdown leaves no mention, reference, link or way out of the block', () => {
  const hostile = [
    '@octocat closes #1, fixes other/repo#2, resolves GH-3 and gh-4',
    'Closes https://github.com/example/engine/issues/5',
    '````',
    '<img src=x onerror=alert(1)><!--',
    '\u202e\u001b[31m',
  ].join('\r\n');

  const result = neutralizeMarkdown(hostile);

  const lines = result.split('\n');
  assert.equal(lines[0], '`````text');
  assert.equal(lines.at(-1), '`````');
  assert.equal(lines.slice(1, -1).some((line) => line.includes('`````')), false);
  assert.doesNotMatch(result, /@\w|#\d|GH-\d|:\/\//i);
  assert.doesNotMatch(result, /[\u202e\u001b\r]/);
});

test('publish creates one pull request with only the two files changed', { timeout }, () => {
  const { candidate, remote, root, request } = createPublishFixture();
  const gitHub = fakeGitHub([]);

  const message = publish(request, gitHub.run);

  assert.equal(message, 'Created pull request #7');
  assert.equal(git(remote, 'diff', '--name-only', 'main', UPDATE_BRANCH), 'parity/SHOWDOWN_COMMIT\nparity/baseline.json');
  assert.equal(git(remote, 'show', `${UPDATE_BRANCH}:parity/SHOWDOWN_COMMIT`), candidate);
  assert.equal(git(remote, 'log', '-1', '--format=%s', UPDATE_BRANCH), UPDATE_TITLE);
  assert.equal(git(root, 'status', '--porcelain'), '');
  const { payload } = gitHub.calls[1];
  assert.equal(payload?.title, UPDATE_TITLE);
  assert.equal(payload?.head, UPDATE_BRANCH);
  assert.equal(payload?.base, 'main');
  assert.match(payload?.body ?? '', /Close and reopen it to run CI/);
});

test('publish updates its pull request without rewriting the branch', { timeout }, () => {
  const { showdown, remote, request } = createPublishFixture();
  publish(request, fakeGitHub([]).run);
  const firstTip = git(remote, 'rev-parse', UPDATE_BRANCH);
  const open = [
    { number: 3, head: { repo: { full_name: 'attacker/engine' } } },
    { number: 4, head: { repo: null } },
    { number: 7, head: { repo: { full_name: REPOSITORY } } },
  ];

  publish(request, fakeGitHub(open).run);
  assert.equal(git(remote, 'rev-parse', UPDATE_BRANCH), firstTip);

  const next = commitFile(showdown, 'sim/battle.ts', 'three');
  rmSync(request.input, { recursive: true });
  const gitHub = fakeGitHub(open);
  const message = publish({ ...request, commit: next, input: writeUpdate(next) }, gitHub.run);

  assert.equal(message, 'Updated pull request #7');
  assert.deepEqual(gitHub.calls.map(({ args }) => args.includes('POST')), [false, false]);
  assert.ok(gitHub.calls[1].args.includes(`repos/${REPOSITORY}/pulls/7`));
  assert.equal(git(remote, 'show', `${UPDATE_BRANCH}:parity/SHOWDOWN_COMMIT`), next);
  git(remote, 'merge-base', '--is-ancestor', firstTip, UPDATE_BRANCH);
});

test('publish says which setting is missing', { timeout }, () => {
  const { request } = createPublishFixture();
  const stderr = 'gh: GitHub Actions is not permitted to create or approve pull requests. (HTTP 403)';
  const gitHub = fakeGitHub([], { status: 1, stdout: '{}', stderr });

  assert.throws(() => publish(request, gitHub.run), /Allow GitHub Actions to create and approve pull requests/);
});

test('publish rejects a commit that is not ahead in the default branch', { timeout }, () => {
  const { showdown, pinned, request } = createPublishFixture();
  git(showdown, 'switch', '--quiet', '--create', 'fork');
  const fork = commitFile(showdown, 'sim/battle.ts', 'fork');
  git(showdown, 'switch', '--quiet', 'main');
  const gitHub = fakeGitHub([]);

  for (const [commit, expected] of [[fork, /not in the default branch/], [pinned, /already the pinned/]] as const) {
    rmSync(request.input, { recursive: true });
    writeUpdate(commit);
    assert.throws(() => publish({ ...request, commit }, gitHub.run), expected);
  }
  assert.deepEqual(gitHub.calls, []);
});

test('publish rejects a commit that the comparison job did not choose', { timeout }, () => {
  const { showdown, remote, request } = createPublishFixture();
  const other = commitFile(showdown, 'sim/battle.ts', 'three');

  assert.throws(() => publish({ ...request, commit: other }, fakeGitHub([]).run), /the update is for/);
  assert.deepEqual(remoteBranches(remote), ['main']);
});

test('publish writes the baseline again instead of the received text', { timeout }, () => {
  const { candidate, remote, request } = createPublishFixture();
  const expected = formatBaseline(baselineOf(candidate));
  const hidden = JSON.stringify(JSON.parse(expected)).replace('{', '{"signatures":{"outcome: hidden":{"issue":1}},');
  writeFileSync(path.join(request.input, 'baseline.json'), hidden);

  publish(request, fakeGitHub([]).run);

  assert.equal(git(remote, 'show', `${UPDATE_BRANCH}:parity/baseline.json`), expected.trim());
});

test('a late retry keeps what main has gained outside the comparison', { timeout }, () => {
  const { remote, root, request } = createPublishFixture();
  const compared = git(root, 'rev-parse', 'HEAD');
  commitFile(root, 'docs/notes.md', 'new');
  git(root, 'push', '--quiet', 'origin', 'main');
  git(root, 'checkout', '--quiet', '--detach', compared);

  publish(request, fakeGitHub([]).run);

  assert.equal(git(remote, 'diff', '--name-only', 'main', UPDATE_BRANCH), 'parity/SHOWDOWN_COMMIT\nparity/baseline.json');
});

test('a late retry is rejected when main has changed what was compared', { timeout }, () => {
  for (const file of ['parity/suites/pr.json', 'src/state.rs']) {
    const { remote, root, request } = createPublishFixture();
    const compared = git(root, 'rev-parse', 'HEAD');
    commitFile(root, file, 'new');
    git(root, 'push', '--quiet', 'origin', 'main');
    git(root, 'checkout', '--quiet', '--detach', compared);

    assert.throws(() => publish(request, fakeGitHub([]).run), /changed in main after this comparison/);
    assert.deepEqual(remoteBranches(remote), ['main']);
    directory = path.join(directory, 'next');
    mkdirSync(directory);
  }
});

test('a late retry does not replace a newer Showdown commit', { timeout }, () => {
  const { showdown, candidate, remote, request } = createPublishFixture();
  const newer = commitFile(showdown, 'sim/battle.ts', 'three');
  rmSync(request.input, { recursive: true });
  publish({ ...request, commit: newer, input: writeUpdate(newer) }, fakeGitHub([]).run);
  const tip = git(remote, 'rev-parse', UPDATE_BRANCH);
  rmSync(request.input, { recursive: true });
  writeUpdate(candidate);

  assert.throws(() => publish(request, fakeGitHub([]).run), /already has the newer Showdown commit/);
  assert.equal(git(remote, 'rev-parse', UPDATE_BRANCH), tip);
});

test('publish writes a harmless report in the job summary', { timeout }, () => {
  const { request } = createPublishFixture();
  const report = '<img src=x> @octocat closes #1\n```\n';
  writeFileSync(path.join(request.input, 'report.md'), report);
  const summary = path.join(directory, 'summary.md');

  publish({ ...request, summary, dryRun: true }, fakeGitHub([]).run);

  assert.equal(readFileSync(summary, 'utf8'), `${neutralizeMarkdown(report)}\n`);
});

test('withoutRunnerControl hides the control variables of Actions', () => {
  const kept = { PATH: 'bin', HOME: 'home', PARITY_BRIDGE: 'bridge', RUNNER_TEMP: 'temp' };
  const hidden = ['GITHUB_ENV', 'GITHUB_PATH', 'GITHUB_OUTPUT', 'GITHUB_STEP_SUMMARY', 'GITHUB_TOKEN', 'ACTIONS_RUNTIME_TOKEN', 'NODE_OPTIONS'];

  const environment = withoutRunnerControl({ ...kept, ...Object.fromEntries(hidden.map((name) => [name, 'x'])) });

  assert.deepEqual(environment, kept);
});

test('publish refuses to run from a commit that is not in main', { timeout }, () => {
  const { root, remote, request } = createPublishFixture();
  commitFile(root, 'local.txt', 'local');

  assert.throws(() => publish(request, fakeGitHub([]).run), /a commit that is in main/);
  assert.deepEqual(remoteBranches(remote), ['main']);
});

test('a dry run only reads', { timeout }, () => {
  const { remote, root, request } = createPublishFixture();
  const objects = git(root, 'count-objects');
  const gitHub = fakeGitHub([{ number: 7, head: { repo: { full_name: REPOSITORY } } }]);

  const message = publish({ ...request, dryRun: true }, gitHub.run);

  assert.match(message, /nothing is published/);
  assert.match(message, /update #7/);
  assert.equal(gitHub.calls.length, 1);
  assert.equal(gitHub.calls[0].payload, null);
  assert.deepEqual(remoteBranches(remote), ['main']);
  assert.equal(git(root, 'count-objects'), objects);
});
