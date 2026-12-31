import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { formatBaseline, isKnown, parseBaseline, readBaseline, updateBaseline, writeBaseline } from '../src/baseline.ts';
import { summarizeSuite } from '../src/battles.ts';
import { InputError } from '../src/types.ts';
import { COMMIT } from './support/battles.ts';

const SUITE = '1'.repeat(64);
const OTHER_SUITE = '2'.repeat(64);

const valid = {
  schemaVersion: 1,
  showdownCommit: COMMIT,
  suiteHash: SUITE,
  signatures: {
    'outcome: b': { issue: 12, note: 'approximation' },
    'outcome: a': { issue: null },
    'outcome: large run': { issue: 7 },
  },
  cases: { 'pr-2#1': ['outcome: b', 'outcome: a'], 'pr-1#0': ['outcome: a'] },
};

const observed = {
  showdownCommit: COMMIT,
  suiteHash: SUITE,
  failedBattles: new Set<string>(),
  uncomparedCases: new Set<string>(),
  inconclusiveCases: new Set<string>(),
  otherSignatures: [],
};

test('the committed baseline belongs to the fixed suite and to the pinned Showdown commit', () => {
  const parity = join(import.meta.dirname, '..');

  const { suiteHash, showdownCommit } = readBaseline(join(parity, 'baseline.json'));

  assert.equal(suiteHash, summarizeSuite(join(parity, 'suites', 'pr.json')).hash);
  assert.equal(showdownCommit, readFileSync(join(parity, 'SHOWDOWN_COMMIT'), 'utf8').trim());
});

test('a baseline that could not be read again is not written', () => {
  const file = join(tmpdir(), `parity-baseline-${process.pid}.json`);
  const signatures = new Map([['outcome: a\nb', { issue: null }]]);

  assert.throws(
    () => writeBaseline(file, { showdownCommit: COMMIT, suiteHash: SUITE, signatures, cases: new Map() }),
    /a signature is empty, too long or has control characters/,
  );
  assert.equal(existsSync(file), false);
});

test('the format is sorted and stable', () => {
  const text = formatBaseline(parseBaseline(JSON.stringify(valid)));

  const written = JSON.parse(text);
  assert.deepEqual(written, { ...valid, cases: { ...valid.cases, 'pr-2#1': ['outcome: a', 'outcome: b'] } });
  assert.deepEqual(Object.keys(written.signatures), ['outcome: a', 'outcome: b', 'outcome: large run']);
  assert.deepEqual(Object.keys(written.cases), ['pr-1#0', 'pr-2#1']);
  assert.equal(formatBaseline(parseBaseline(text.replaceAll('\n', '\r\n'))), text);
});

const invalid: [string, unknown, string][] = [
  ['list', [], 'baseline: must be an object'],
  ['unknown key', { ...valid, extra: 1 }, 'baseline: unknown key "extra"'],
  ['version', { ...valid, schemaVersion: 2 }, 'baseline: schemaVersion: must be 1'],
  ['commit', { ...valid, showdownCommit: 'abc' }, 'baseline: showdownCommit: must match ^[0-9a-f]{40}$'],
  ['suite', { ...valid, suiteHash: 1 }, 'baseline: suiteHash: must match ^[0-9a-f]{64}$'],
  ['signatures', { ...valid, signatures: null }, 'baseline: signatures: must be an object'],
  [
    'issue',
    { ...valid, signatures: { x: { issue: 0 } }, cases: {} },
    'baseline: signatures["x"].issue: must be a positive integer or null',
  ],
  ['note', { ...valid, signatures: { x: { issue: 1, note: 2 } }, cases: {} }, 'baseline: signatures["x"].note: must be a short text without control characters'],
  ['signature key', { ...valid, signatures: { x: { issue: 1, url: 'x' } }, cases: {} }, 'baseline: signatures["x"]: unknown key "url"'],
  ['signature text', { ...valid, signatures: { 'a\nb': { issue: 1 } }, cases: {} }, 'baseline: signatures: a signature is empty, too long or has control characters'],
  ['case name', { ...valid, cases: { 'pr-1': ['outcome: a'] } }, `baseline: cases["pr-1"]: must match ^[A-Za-z0-9._-]{1,64}#\\d{1,4}$`],
  ['unlisted signature', { ...valid, cases: { 'pr-1#0': ['x'] } }, 'baseline: cases["pr-1#0"]: must be a list of signatures of the baseline'],
  ['inherited signature', { ...valid, cases: { 'pr-1#0': ['toString'] } }, 'baseline: cases["pr-1#0"]: must be a list of signatures of the baseline'],
];

for (const [name, value, message] of invalid) {
  test(`baseline error: ${name}`, () => {
    assert.throws(
      () => parseBaseline(JSON.stringify(value)),
      (error) => error instanceof InputError && error.message === message,
    );
  });
}

test('a signature is known in any suite, but only in its listed cases of the fixed suite', () => {
  const baseline = parseBaseline(JSON.stringify(valid));

  assert.equal(isKnown(baseline, SUITE, 'pr-1#0', 'outcome: a'), true);
  assert.equal(isKnown(baseline, SUITE, 'pr-1#1', 'outcome: a'), false);
  assert.equal(isKnown(baseline, SUITE, 'pr-1#0', 'outcome: b'), false);
  assert.equal(isKnown(baseline, OTHER_SUITE, 'pr-1#1', 'outcome: a'), true);
  assert.equal(isKnown(baseline, OTHER_SUITE, 'pr-1#1', 'outcome: c'), false);
});

test('an update keeps issues and notes, removes what the suite no longer shows and adds what is new', () => {
  const previous = parseBaseline(JSON.stringify(valid));
  const cases = new Map([['pr-2#1', ['outcome: b', 'outcome: c']]]);

  const updated = updateBaseline(previous, { ...observed, cases, otherSignatures: ['outcome: d'] });

  assert.deepEqual(Object.fromEntries(updated.signatures), {
    'outcome: b': { issue: 12, note: 'approximation' },
    'outcome: large run': { issue: 7 },
    'outcome: c': { issue: null },
    'outcome: d': { issue: null },
  });
  assert.deepEqual(updated.cases, cases);
});

test('an update with another suite removes no signature', () => {
  const previous = parseBaseline(JSON.stringify(valid));

  const updated = updateBaseline(previous, { ...observed, suiteHash: OTHER_SUITE, cases: new Map() });

  assert.deepEqual(updated.signatures, previous.signatures);
  assert.equal(updated.cases.size, 0);
  assert.equal(updated.suiteHash, OTHER_SUITE);
});

test('battles that failed keep their previous cases', () => {
  const previous = parseBaseline(JSON.stringify(valid));
  const failedBattles = new Set(['pr-2']);

  const updated = updateBaseline(previous, { ...observed, cases: new Map(), failedBattles });

  assert.deepEqual([...updated.cases], [['pr-2#1', ['outcome: b', 'outcome: a']]]);
  assert.deepEqual([...updated.signatures.keys()].sort(), ['outcome: a', 'outcome: b', 'outcome: large run']);
});

test('a case that the engine did not let compare keeps its previous signatures', () => {
  const previous = parseBaseline(JSON.stringify(valid));
  const cases = new Map([['pr-2#1', ['engine-error: c']]]);

  const updated = updateBaseline(previous, { ...observed, cases, uncomparedCases: new Set(['pr-2#1']) });

  assert.deepEqual([...updated.cases], [['pr-2#1', ['outcome: b', 'outcome: a', 'engine-error: c']]]);
  assert.deepEqual(updated.signatures.get('outcome: b'), { issue: 12, note: 'approximation' });
});

test('a case with an inconclusive check keeps only its probability signatures', () => {
  const signatures = { 'outcome: a': { issue: 1 }, 'probability: a': { issue: 2 } };
  const previous = parseBaseline(JSON.stringify({ ...valid, signatures, cases: { 'pr-1#0': Object.keys(signatures), 'pr-1#1': ['probability: a'] } }));

  const updated = updateBaseline(previous, { ...observed, cases: new Map(), inconclusiveCases: new Set(['pr-1#0']) });

  assert.deepEqual([...updated.cases], [['pr-1#0', ['probability: a']]]);
  assert.deepEqual([...updated.signatures], [['probability: a', { issue: 2 }]]);
});

test('the first baseline starts without issues', () => {
  const updated = updateBaseline(null, { ...observed, cases: new Map([['pr-1#0', ['outcome: a']]]) });

  assert.deepEqual([...updated.signatures], [['outcome: a', { issue: null }]]);
});
