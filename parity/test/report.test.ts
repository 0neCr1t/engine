import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { buildReport, formatMarkdown } from '../src/report.ts';
import type { Report } from '../src/report.ts';
import { failedResult } from '../src/worker.ts';
import { COMMIT, HASH, makeBattle } from './support/battles.ts';

function shuffled(count: number): number[] {
  return Array.from({ length: count }, (_, index) => (index * 7919) % count);
}

function withRun(count: number, signatureOf: (index: number) => string, check: (reportFor: (order: number[]) => Report) => void) {
  const directory = mkdtempSync(join(tmpdir(), 'parity-test-'));
  const header = {
    formatVersion: 3,
    suiteHash: '1'.repeat(64),
    suiteBattles: count,
    showdownCommit: COMMIT,
    bridgeHash: HASH,
    comparatorHash: HASH,
    leafBudget: 8,
    shard: '1/1',
  };
  const lineOf = (index: number) => {
    const battle = makeBattle(`b-${index}`);
    const result = {
      ...failedResult(battle, []),
      pathDigest: `path ${index}`,
      decisions: [['move 1', null]],
      stats: { leaves: 1, unexploredMass: 1 / (index + 3), probabilityChecks: 0, inconclusiveChecks: 0, comparedDecisions: 1, uncomparedDecisions: 0 },
      divergences: [{ kind: 'outcome', signature: signatureOf(index), decision: 0, turn: 1, detail: index }],
    };
    return JSON.stringify({ index, result, battle });
  };
  try {
    check((order) => {
      writeFileSync(join(directory, 'results.jsonl'), `${[JSON.stringify(header), ...order.map(lineOf)].join('\n')}\n`);
      return buildReport([directory], null);
    });
  } finally {
    rmSync(directory, { recursive: true });
  }
}

test('occurrences are bounded, in suite order, and the summary does not depend on the order of the lines', () => {
  const count = 5000;

  withRun(count, () => 'outcome: `a` | b', (reportFor) => {
    const report = reportFor(shuffled(count));

    assert.deepEqual(report, reportFor(Array.from({ length: count }, (_, index) => index)));
    const [found] = report.new;
    assert.equal(found.count, count);
    assert.equal(found.occurrences.length, 1000);
    assert.equal(found.omittedOccurrences, 4000);
    assert.deepEqual(found.occurrences.slice(-2), ['b-998#0', 'b-999#0']);
    assert.equal(found.example.battle.id, 'b-0');
    assert.match(formatMarkdown(report), /\| `outcome: 'a' \\\| b` \|  \| 5000 \| `b-0#0`, .* and 4995 more \|/);
  });
});

test('the first 1,000 signatures have details and the others keep an example to reproduce them', () => {
  const count = 7000;

  withRun(count, (index) => `outcome: ${index % 3500}`, (reportFor) => {
    const report = reportFor(shuffled(count));

    assert.deepEqual(report, reportFor(Array.from({ length: count }, (_, index) => index)));
    assert.equal(report.new.length, 3500);
    for (const { signature, example } of report.new) {
      const index = Number(signature.slice('outcome: '.length));
      assert.equal(example.battle.id, `b-${index}`);
      assert.equal(example.detail, index < 1000 ? index : undefined);
    }
  });
});
