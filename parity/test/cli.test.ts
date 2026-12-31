import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, truncateSync, writeFileSync, copyFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { after, before, test } from 'node:test';
import { setTimeout as wait } from 'node:timers/promises';
import { summarizeSuite } from '../src/battles.ts';
import { automaticJobs, createDirectory, runBattles } from '../src/runner.ts';
import { COMMIT, HASH, makeBattle, writeBattles } from './support/battles.ts';

const FAKE_CLI = join(import.meta.dirname, 'support', 'fake-cli.ts');
const BATTLES = 40;

let directory: string;
let suite: string;
let bridge: string;
let whole: string;

interface Outcome {
  status: number | null;
  stdout: string;
  stderr: string;
}

function start(args: string[], env: Record<string, string> = {}): { child: ChildProcess; outcome: Promise<Outcome> } {
  const child = spawn(process.execPath, [FAKE_CLI, ...args], {
    env: { ...process.env, PARITY_BRIDGE: bridge, FAKE_MARKS: directory, ...env },
  });
  const outcome = new Promise<Outcome>((resolve) => {
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => (stdout += chunk));
    child.stderr.on('data', (chunk) => (stderr += chunk));
    child.on('close', (status) => resolve({ status, stdout, stderr }));
  });
  return { child, outcome };
}

function parity(...args: string[]): Promise<Outcome> {
  return start(args).outcome;
}

function reportOf(run: string): string[] {
  return ['report.json', 'report.md'].map((name) => readFileSync(join(run, name), 'utf8'));
}

function jsonReport(run: string) {
  return JSON.parse(reportOf(run)[0]);
}

function writeSuite(name: string, ids: string[]): string {
  const file = join(directory, `${name}.json`);
  writeBattles(file, ids.map((id) => makeBattle(id)));
  return file;
}

function assertCleanError({ status, stderr }: Outcome, message: RegExp): void {
  assert.equal(status, 2);
  assert.match(stderr, message);
  assert.doesNotMatch(stderr, /^\s+at /m);
}

before(async () => {
  directory = mkdtempSync(join(tmpdir(), 'parity-test-'));
  bridge = join(directory, 'bridge');
  whole = join(directory, 'whole');
  writeFileSync(bridge, 'bridge');
  suite = writeSuite('suite', Array.from({ length: BATTLES }, (_, index) => `${index === 20 ? 'noisy' : 'b'}-${index}`));

  const { status, stderr } = await parity('run', '--battles', suite, '--out', whole, '--jobs', '1');

  assert.equal(status, 1, stderr);
});

after(() => rmSync(directory, { recursive: true, force: true }));

test('help and unknown arguments', async () => {
  const help = await parity('run', '--help');
  assert.equal(help.status, 0);
  assert.match(help.stdout, /Exit codes/);

  assertCleanError(await parity('unknown'), /unknown command "unknown"/);
  assertCleanError(await parity('run', '--nope'), /Unknown option/);
  assertCleanError(await parity('run', '--out', join(directory, 'x')), /--battles is required/);
  for (const shard of ['0/2', '3/2', '1', '1/0']) {
    assertCleanError(await parity('run', '--battles', suite, '--out', join(directory, 'x'), '--shard', shard), /--shard/);
  }
  assertCleanError(await parity('run', '--battles', suite, '--out', join(directory, 'x'), '--jobs', '0'), /--jobs/);
  assertCleanError(await parity('run', '--battles', join(directory, 'none'), '--out', join(directory, 'x')), /ENOENT/);
  assert.equal(existsSync(join(directory, 'x')), false);
});

test('generate receives its own arguments', async () => {
  const { status, stdout } = await parity('generate', '--count', '3');

  assert.equal(status, 0);
  assert.equal(stdout, '--count 3\n');
  assertCleanError(await parity('generate', '--count', '0'), /^error: generate: --count is invalid$/m);
});

test('the report has totals, counts, ordered cases and a self-contained example', () => {
  const report = jsonReport(whole);

  assert.deepEqual(report.totals, {
    suiteBattles: BATTLES,
    battles: BATTLES,
    endedBattles: 20,
    battlesWithDivergences: 15,
    turns: 120,
    decisions: 120,
    comparedDecisions: 120,
    uncomparedDecisions: 0,
    comparedPercentage: 100,
    leaves: 320,
    unexploredMass: report.totals.unexploredMass,
    probabilityChecks: 120,
    inconclusiveChecks: 40,
  });
  const harmonic = Array.from({ length: BATTLES }, (_, index) => 0.1 / (index + 1)).reduce((sum, mass) => sum + mass, 0);
  assert.ok(Math.abs(report.totals.unexploredMass - harmonic) < 1e-4);
  const [common, rare] = report.new;
  assert.equal(common.signature, 'outcome: common');
  assert.equal(common.count, 14);
  assert.deepEqual(common.occurrences.slice(0, 3), ['b-0#1', 'b-3#1', 'b-6#1']);
  assert.deepEqual(rare.occurrences, ['noisy-20#0', 'noisy-20#2']);
  assert.equal(rare.example.decision, 0);
  assert.deepEqual(rare.example.battle, { ...makeBattle('noisy-20'), decisions: [['move 1', 'move 1']] });
  assert.doesNotMatch(reportOf(whole).join(''), /parity-test-|[A-Z]:\\\\/);
});

test('the summary and the reports show the decisions that the engine did not let compare', async () => {
  const baseline = join(directory, 'failing-baseline.json');
  const run = join(directory, 'failing-run');
  const failing = writeSuite('failing', ['failing-1', 'b-2']);
  await parity('update-baseline', '--battles', failing, '--baseline', baseline);
  const content = JSON.parse(readFileSync(baseline, 'utf8'));
  delete content.cases['failing-1#1'];
  writeFileSync(baseline, JSON.stringify(content));

  const { status, stdout } = await parity('run', '--battles', failing, '--out', run, '--baseline', baseline);

  assert.equal(status, 1);
  assert.match(stdout, /4 of 6 decisions compared \(66\.66 %\), 2 decisions not compared/);
  const { comparedDecisions, uncomparedDecisions, comparedPercentage } = jsonReport(run).totals;
  assert.deepEqual([comparedDecisions, uncomparedDecisions, comparedPercentage], [4, 2, 66.66]);
  const markdown = reportOf(run)[1];
  assert.match(markdown, /\| Decisions compared \| 4 \(66\.66 %\) \|\n\| Decisions not compared \| 2 \|/);
  assert.match(markdown, /## Decisions not compared\n\n\| Signature \| Decisions \|\n\| --- \| --- \|\n\| `engine-error: bad item` \| 2 \|\n/);
  assert.doesNotMatch(reportOf(whole)[1], /## Decisions not compared/);
});

test('several processes and shards give the bytes of a single run', async () => {
  const parallel = join(directory, 'parallel');
  const first = join(directory, 'first');
  const second = join(directory, 'second');
  const merged = join(directory, 'merged');

  assert.equal((await parity('run', '--battles', suite, '--out', parallel, '--jobs', '4')).status, 1);
  assert.equal((await parity('run', '--battles', suite, '--out', first, '--shard', '1/2', '--jobs', '2')).status, 1);
  assert.equal((await parity('run', '--battles', suite, '--out', second, '--shard', '2/2', '--jobs', '3')).status, 1);
  assert.equal((await parity('report', '--out', merged, second, first)).status, 1);

  assert.deepEqual(reportOf(parallel), reportOf(whole));
  assert.deepEqual(reportOf(merged), reportOf(whole));
  assertCleanError(await parity('report', '--out', merged, first), /20 battles of the suite are missing/);
  assertCleanError(await parity('report', '--out', merged, first, first), /more than once/);
  assertCleanError(await parity('report', '--out', merged, directory), /does not contain a run/);
});

test('a run resumes after a write was cut at any point', async () => {
  const results = readFileSync(join(whole, 'results.jsonl'));
  const firstLine = results.indexOf('\n') + 1;
  const cuts = [0, 10, firstLine, firstLine + 5, Math.floor(results.length / 2), results.length - 1];

  for (const cut of cuts) {
    const run = join(directory, `cut-${cut}`);
    mkdirSync(run);
    copyFileSync(join(whole, 'results.jsonl'), join(run, 'results.jsonl'));
    truncateSync(join(run, 'results.jsonl'), cut);

    assertCleanError(await parity('run', '--battles', suite, '--out', run), /already contains a run/);
    const { status, stderr } = await parity('run', '--battles', suite, '--out', run, '--jobs', '3', '--resume');

    assert.equal(status, 1, stderr);
    assert.deepEqual(reportOf(run), reportOf(whole));
  }
});

test('a damaged line in the middle is an error', async () => {
  const run = join(directory, 'damaged');
  mkdirSync(run);
  const lines = readFileSync(join(whole, 'results.jsonl'), 'utf8').split('\n');
  lines[3] = lines[3].slice(0, 30);
  writeFileSync(join(run, 'results.jsonl'), lines.join('\n'));

  assertCleanError(await parity('run', '--battles', suite, '--out', run, '--resume'), /line 4: is not valid JSON/);
});

test('resuming or merging another run is refused', async () => {
  const otherSuite = writeSuite('other', ['b-1']);
  const otherBridge = join(directory, 'other-bridge');
  writeFileSync(otherBridge, 'other');
  const again = (battles: string, ...options: string[]) =>
    ['run', '--battles', battles, '--out', whole, '--resume', ...options];

  assertCleanError(await parity(...again(otherSuite)), /different suiteHash, suiteBattles/);
  assertCleanError(await parity(...again(suite, '--leaf-budget', '9')), /different leafBudget/);
  assertCleanError(await parity(...again(suite, '--shard', '1/2')), /different shard/);
  assertCleanError(await parity(...again(suite, '--bridge', otherBridge)), /different bridgeHash/);
  const otherCommit = { FAKE_COMMIT: 'b'.repeat(40) };
  assertCleanError(await start(again(suite), otherCommit).outcome, /different showdownCommit/);
  const otherComparator = { FAKE_COMPARATOR: 'd'.repeat(64) };
  assertCleanError(await start(again(suite), otherComparator).outcome, /different comparatorHash/);

  const other = join(directory, 'other-run');
  await parity('run', '--battles', suite, '--out', other, '--shard', '2/2', '--leaf-budget', '9');
  assertCleanError(await parity('report', '--out', join(directory, 'mixed'), whole, other), /different leafBudget/);

  const changed = join(directory, 'changed-run');
  await start(['run', '--battles', suite, '--out', changed, '--shard', '2/2'], otherComparator).outcome;
  assertCleanError(await parity('report', '--out', join(directory, 'mixed'), whole, changed), /different comparatorHash/);
  assert.doesNotMatch(reportOf(changed).join(''), /comparatorHash|d{64}/);

  const half = join(directory, 'half-run');
  await parity('run', '--battles', suite, '--out', half, '--shard', '2/2');
  assertCleanError(await parity('report', '--out', join(directory, 'mixed'), whole, half), /is part 2\/2, but the first run is part 1\/1/);
});

test('the header and the results of a run are checked', async () => {
  const [header, ...results] = readFileSync(join(whole, 'results.jsonl'), 'utf8').trim().split('\n');
  const damaged = join(directory, 'invalid-run');
  mkdirSync(damaged);
  const check = async (first: string, second: string, message: RegExp) => {
    writeFileSync(join(damaged, 'results.jsonl'), `${first}\n${second}\n`);
    assertCleanError(await parity('report', '--out', join(directory, 'never'), damaged), message);
  };
  const withHeader = (change: object) => JSON.stringify({ ...JSON.parse(header), ...change });
  const withStored = (change: object) => JSON.stringify({ ...JSON.parse(results[0]), ...change });
  const withResult = (change: object) => withStored({ result: { ...JSON.parse(results[0]).result, ...change } });

  await check(withHeader({ suiteBattles: 2e9 }), results[0], /suiteBattles: must be an integer between 1 and 1000000/);
  await check(withHeader({ leafBudget: 1e9 }), results[0], /leafBudget: must be an integer/);
  await check(withHeader({ comparatorHash: 'x' }), results[0], /comparatorHash: must match/);
  await check(withHeader({ shard: '3/2' }), results[0], /shard must be i\/n/);
  await check(withHeader({ shard: '2/2' }), withStored({ index: 0 }), /line 2: does not belong to its shard/);
  for (const index of [-1, 0.5, BATTLES, '0']) {
    await check(header, withStored({ index }), /line 2: is not a valid result/);
  }
  const divergence = { kind: 'outcome', signature: 'outcome: x', decision: 0, turn: 1 };
  for (const change of [
    { id: 'a b' },
    { id: undefined },
    { stats: {} },
    { decisions: 'move' },
    { comparatorErrors: [1] },
    { divergences: [{ ...divergence, signature: 1 }] },
    { divergences: [{ ...divergence, decision: 3 }] },
  ]) {
    await check(header, withResult(change), /line 2: is not a valid result/);
  }
  await check(header, ' '.repeat(65 * 1024 ** 2), /has a line that is too long/);
  assert.equal(existsSync(join(directory, 'never')), false);
});

test('a battle is retried once when its worker dies', async () => {
  const run = join(directory, 'dies');
  const battles = writeSuite('dies', ['b-1', 'die-once-2', 'die-always-3', 'b-4']);

  const { status, stderr } = await parity('run', '--battles', battles, '--out', run, '--jobs', '2');

  assert.equal(status, 2);
  assert.match(stderr, /die-once-2": the worker process died \(attempt 1 of 2\)/);
  const { totals, comparatorErrors } = jsonReport(run);
  assert.equal(totals.battles, 4);
  assert.deepEqual(comparatorErrors, {
    battles: 1,
    messages: ['battle "die-always-3": the worker process died'],
    omittedMessages: 0,
  });
});

test('illegal teams and Showdown exceptions are comparator errors, not divergences', async () => {
  const run = join(directory, 'illegal');
  const file = join(directory, 'illegal.json');
  const illegal = makeBattle('b-1');
  illegal.teams[1][0].species = 'Missingno';
  writeBattles(file, [illegal, makeBattle('b-2', 'unknown'), makeBattle('throw-1'), makeBattle('b-4')]);

  const { status } = await parity('run', '--battles', file, '--out', run);
  const validation = await parity('validate', '--battles', file);

  assert.equal(status, 2);
  const messages = [
    'battle "b-1": teams[1]: Missingno is illegal',
    'battle "b-2": format: "unknown" does not exist in Showdown',
    'battle "throw-1": Showdown exception',
  ];
  assert.deepEqual(jsonReport(run).comparatorErrors.messages, messages);
  assert.deepEqual(jsonReport(run).new, []);
  assert.equal(validation.status, 2);
  assert.equal(validation.stderr, `${messages[0]}\n${messages[1]}\n`);
  assert.equal(validation.stdout, '2 of 4 battles are valid\n');
  assert.equal((await parity('validate', '--battles', suite)).status, 0);
});

test('a worker that cannot start stops the run', async () => {
  const run = join(directory, 'broken');

  const outcome = await start(['run', '--battles', suite, '--out', run, '--jobs', '2'], { FAKE_BRIDGE: 'broken' }).outcome;

  assertCleanError(outcome, /a worker process could not start/);
});

test('the baseline separates new, known and resolved divergences', async () => {
  const baseline = join(directory, 'baseline.json');
  const run = join(directory, 'against-baseline');
  const compare = () => parity('run', '--battles', suite, '--out', run, '--resume', '--baseline', baseline);

  const update = await parity('update-baseline', '--battles', suite, '--baseline', baseline);
  assert.equal(update.status, 0, update.stderr);
  assert.equal((await compare()).status, 0);
  assert.equal(jsonReport(run).known.length, 2);

  const content = JSON.parse(readFileSync(baseline, 'utf8'));
  content.signatures['outcome: common'] = { issue: 5, note: 'a note' };
  delete content.cases['b-3#1'];
  content.cases['b-1#0'] = ['outcome: common'];
  writeFileSync(baseline, JSON.stringify(content));
  assert.equal((await compare()).status, 1);
  const report = jsonReport(run);
  assert.deepEqual(report.new.map((entry: any) => [entry.issue, entry.occurrences]), [[5, ['b-3#1']]]);
  assert.deepEqual(report.known.map((entry: any) => entry.count), [13, 2]);
  assert.deepEqual(report.resolved, [{ signature: 'outcome: common', issue: 5, cases: ['b-1#0'] }]);

  const repeated = ['update-baseline', '--battles', suite, '--baseline', baseline, '--out', run, '--resume'];
  assert.equal((await parity(...repeated)).status, 0);
  const updated = JSON.parse(readFileSync(baseline, 'utf8'));
  assert.deepEqual(updated.signatures['outcome: common'], { issue: 5, note: 'a note' });
  assert.deepEqual(updated.cases['b-3#1'], ['outcome: common']);
  assert.equal('b-1#0' in updated.cases, false);
});

test('a case that the engine did not let compare is not resolved', async () => {
  const baseline = join(directory, 'hidden-baseline.json');
  const run = join(directory, 'hidden-run');
  const battles = writeSuite('hidden', ['failing-1']);
  const update = ['update-baseline', '--battles', battles, '--baseline', baseline];
  await parity(...update);
  const content = JSON.parse(readFileSync(baseline, 'utf8'));
  content.signatures['outcome: hidden'] = { issue: 5 };
  content.cases['failing-1#1'].push('outcome: hidden');
  content.cases['failing-1#2'] = ['outcome: hidden'];
  writeFileSync(baseline, JSON.stringify(content));

  await parity('run', '--battles', battles, '--out', run, '--baseline', baseline);
  await parity(...update);

  assert.deepEqual(jsonReport(run).resolved, [{ signature: 'outcome: hidden', issue: 5, cases: ['failing-1#2'] }]);
  const updated = JSON.parse(readFileSync(baseline, 'utf8'));
  assert.deepEqual(updated.cases['failing-1#1'], ['engine-error: bad item', 'outcome: hidden']);
  assert.equal('failing-1#2' in updated.cases, false);
  assert.deepEqual(updated.signatures['outcome: hidden'], { issue: 5 });
});

test('a probability is not resolved by a decision with an inconclusive check', async () => {
  const baseline = join(directory, 'inconclusive-baseline.json');
  const run = join(directory, 'inconclusive-run');
  const battles = writeSuite('inconclusive', ['b-1']);
  const update = ['update-baseline', '--battles', battles, '--baseline', baseline];
  await parity(...update);
  const content = JSON.parse(readFileSync(baseline, 'utf8'));
  content.signatures['probability: hidden'] = { issue: 5 };
  content.cases = { 'b-1#1': ['probability: hidden'], 'b-1#2': ['probability: hidden'] };
  writeFileSync(baseline, JSON.stringify(content));

  await parity('run', '--battles', battles, '--out', run, '--baseline', baseline);
  await parity(...update);

  assert.deepEqual(jsonReport(run).resolved, [{ signature: 'probability: hidden', issue: 5, cases: ['b-1#1'] }]);
  assert.deepEqual(JSON.parse(readFileSync(baseline, 'utf8')).cases, { 'b-1#2': ['probability: hidden'] });
});

test('only update-baseline accepts the baseline of another Showdown commit', async () => {
  const baseline = join(directory, 'moved.json');
  const quiet = writeSuite('moved-suite', ['b-1']);
  const next = { FAKE_COMMIT: 'b'.repeat(40) };
  const update = ['update-baseline', '--battles', quiet, '--baseline', baseline];
  await parity(...update);

  const run = join(directory, 'moved-run');
  const refused = await start(['run', '--battles', quiet, '--out', run, '--baseline', baseline], next).outcome;
  assertCleanError(refused, /baseline: showdownCommit: is a{40}, but the run uses b{40}/);
  assert.equal(existsSync(run), false);

  await start(['run', '--battles', quiet, '--out', run], next).outcome;
  assertCleanError(await parity('report', '--out', run, '--baseline', baseline, run), /showdownCommit: is a{40}/);

  assert.equal((await start(update, next).outcome).status, 0);
  assert.equal(JSON.parse(readFileSync(baseline, 'utf8')).showdownCommit, next.FAKE_COMMIT);
});

test('a baseline adds the signatures of the report of another run', async () => {
  const baseline = join(directory, 'extended.json');
  const quiet = writeSuite('quiet', ['b-1']);

  await parity('update-baseline', '--battles', quiet, '--baseline', baseline, '--report', join(whole, 'report.json'));
  const run = await parity('run', '--battles', suite, '--out', join(directory, 'extended'), '--baseline', baseline);

  assert.deepEqual(JSON.parse(readFileSync(baseline, 'utf8')).cases, {});
  assert.equal(run.status, 0);
});

test('a divergence is reproduced from the report alone or from its case', async () => {
  const report = join(directory, 'moved-report.json');
  copyFileSync(join(whole, 'report.json'), report);

  const fromReport = await parity('reproduce', '--report', report, '--signature', 'outcome: rare');
  const fromCase = await parity('reproduce', '--battles', suite, '--case', 'noisy-20#2');
  const absent = await parity('reproduce', '--battles', suite, '--case', 'b-1#0');

  assert.equal(fromReport.status, 1);
  const shown = JSON.parse(fromReport.stdout);
  assert.equal(shown.battle.id, 'noisy-20');
  assert.deepEqual(shown.divergences.map((divergence: any) => divergence.decision), [0]);
  assert.equal(fromCase.status, 1);
  assert.equal(JSON.parse(fromCase.stdout).divergences[0].signature, 'outcome: rare');
  assert.equal(absent.status, 0);
  assertCleanError(await parity('reproduce', '--report', report, '--signature', 'none'), /does not contain the signature/);
  assertCleanError(await parity('reproduce', '--report', suite, '--signature', 'x'), /is not a report/);
  assertCleanError(await parity('reproduce', '--battles', suite, '--case', 'none#1'), /does not contain the battle "none"/);
  assertCleanError(await parity('reproduce', '--battles', suite), /needs either/);
  assertCleanError(
    await parity('reproduce', '--battles', suite, '--case', 'b-1#3'),
    /battle "b-1" has no decision 3; use one between 0 and 2/,
  );
  const content = JSON.parse(reportOf(whole)[0]);
  const refused = async (change: object, message: RegExp) => {
    writeFileSync(report, JSON.stringify({ ...content, ...change }));
    assertCleanError(await parity('reproduce', '--report', report, '--signature', 'outcome: rare'), message);
  };
  await refused({ leafBudget: 1_000_001 }, /leafBudget: must be an integer between 1 and 1000000/);
  await refused({ showdownCommit: 'x' }, /showdownCommit: must match/);
  await refused({ known: [{ signature: 1 }] }, /is not a report/);
});

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

async function eventually(condition: () => boolean): Promise<void> {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (condition()) return;
    await wait(50);
  }
  assert.fail('the condition was not met in time');
}

function finishedBattles(run: string): number {
  const file = join(run, 'results.jsonl');
  return existsSync(file) ? readFileSync(file, 'utf8').split('\n').length - 2 : 0;
}

test('a killed run leaves no processes and resumes', async () => {
  const run = join(directory, 'killed');
  const marks = join(directory, 'killed-marks');
  mkdirSync(marks);
  const slow = writeSuite('slow', Array.from({ length: 12 }, (_, index) => `slow-${index}`));
  const args = ['run', '--battles', slow, '--out', run, '--jobs', '2'];

  const { child, outcome } = start(args, { FAKE_MARKS: marks });
  await eventually(() => finishedBattles(run) >= 2);
  child.kill('SIGKILL');
  await outcome;

  const pids = readFileSync(join(marks, 'pids'), 'utf8').trim().split('\n').map(Number);
  assert.equal(pids.length, 2);
  await eventually(() => !pids.some(isAlive));
  assert.ok(finishedBattles(run) < 12);
  assert.equal((await parity(...args, '--resume')).status, 1);
  assert.equal(jsonReport(run).totals.battles, 12);
});

test('a large run stores one example of each signature per process and reports the same', async () => {
  const large = writeSuite('large', Array.from({ length: 2001 }, (_, index) => `b-${index}`));
  const compare = async (name: string, jobs: string) => {
    const run = join(directory, name);
    assert.equal((await parity('run', '--battles', large, '--out', run, '--jobs', jobs)).status, 1);
    return run;
  };

  const run = await compare('large-run', '4');
  const other = await compare('large-run-again', '3');

  const stored = readFileSync(join(run, 'results.jsonl'), 'utf8').split('\n');
  assert.equal(stored.filter((line) => line.includes('"detail"')).length <= 4, true);
  assert.deepEqual(reportOf(run), reportOf(other));
  const [common] = jsonReport(run).new;
  assert.deepEqual([common.count, common.occurrences.length, common.omittedOccurrences], [667, 667, 0]);
  assert.equal(common.example.battle.id, 'b-0');
  const baseline = join(directory, 'large-baseline.json');
  assertCleanError(await parity('update-baseline', '--battles', large, '--baseline', baseline), /at most 2000 battles/);
});

test('Ctrl+C stops the workers and leaves the run resumable', async () => {
  const run = join(directory, 'interrupted');
  const slow = writeSuite('slow-again', Array.from({ length: 8 }, (_, index) => `slow-${index}`));
  process.env.FAKE_MARKS = directory;

  const running = runBattles({
    battlesFile: slow,
    suite: summarizeSuite(slow),
    out: run,
    shard: { index: 1, count: 1 },
    jobs: 2,
    resume: false,
    leafBudget: 8,
    bridge,
    bridgeHash: HASH,
    comparatorHash: HASH,
    showdownCommit: COMMIT,
    program: [process.execPath, FAKE_CLI],
  });
  await eventually(() => finishedBattles(run) >= 2);
  process.emit('SIGINT');

  assert.equal(await running, false);
  const stored = finishedBattles(run);
  assert.ok(stored >= 2 && stored < 8);
  assert.equal(process.listenerCount('SIGINT'), 0);
});

test('a directory that exists can be created again through a relative path', () => {
  const path = join('..', relative(join(process.cwd(), '..'), process.cwd()));

  createDirectory(path);

  assert.equal(existsSync(path), true);
});

test('the automatic number of processes respects processors, memory and work', () => {
  const gibibyte = 1024 ** 3;

  assert.equal(automaticJobs(1000, 24, 64 * gibibyte), 24);
  assert.equal(automaticJobs(3, 24, 64 * gibibyte), 3);
  assert.equal(automaticJobs(1000, 24, 5 * gibibyte), 9);
  assert.equal(automaticJobs(1000, 24, 0), 1);
});
