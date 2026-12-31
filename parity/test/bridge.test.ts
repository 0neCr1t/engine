import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { after, afterEach, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { startBridge } from '../src/bridge.ts';
import type { EngineAnswer, EngineBridge } from '../src/types.ts';

const extension = process.platform === 'win32' ? '.exe' : '';
const executable =
  process.env.PARITY_BRIDGE ??
  fileURLToPath(new URL(`../bridge/target/release/parity-bridge${extension}`, import.meta.url));
const proxy = fileURLToPath(new URL('./support/proxy-bridge.ts', import.meta.url));
const states = readFileSync(new URL('../../data/doubles_champions_vgc.txt', import.meta.url), 'utf8')
  .split(/\r?\n/)
  .filter((line) => line !== '');
const battle = states[3];
const none = 'none;none';

const bridge = await startBridge(executable);
const opened: EngineBridge[] = [];

after(() => bridge.close());
afterEach(async () => {
  for (const item of opened.splice(0)) await item.close();
});

function expectOk(answer: EngineAnswer): Extract<EngineAnswer, { kind: 'ok' }> {
  assert.equal(answer.kind, 'ok', JSON.stringify(answer));
  return answer as Extract<EngineAnswer, { kind: 'ok' }>;
}

async function startProxy(fault: string, only = '', timeoutMs?: number): Promise<EngineBridge> {
  Object.assign(process.env, {
    PARITY_REAL_BRIDGE: executable,
    PARITY_PROXY_FAULT: fault,
    PARITY_PROXY_ONLY: only,
  });
  const faulty = await startBridge(proxy, timeoutMs);
  opened.push(faulty);
  return faulty;
}

async function legalActions(state: string): Promise<[string, string]> {
  const { options } = expectOk(await bridge.ask(state, none, none, false));
  return [options[0][0], options[1][0]];
}

test('answers a real state in both damage views', async () => {
  const actions = await legalActions(battle);

  const views = await Promise.all(
    [false, true].map(async (branchOnDamage) => expectOk(await bridge.ask(battle, ...actions, branchOnDamage))),
  );

  for (const view of views) {
    assert.deepEqual(view.legal, [true, true]);
    assert.equal(view.restored, true);
    const total = view.branches.reduce((sum, [percentage]) => sum + percentage, 0);
    assert.ok(Math.abs(total - 100) < 0.01, String(total));
  }
  assert.ok(views[1].branches.length > views[0].branches.length);
});

test('an invalid state and an invalid action are errors', async () => {
  const badState = await bridge.ask('nonsense', none, none, false);
  const badAction = await bridge.ask(battle, 'nonsense', none, false);

  assert.equal(badState.kind, 'error');
  assert.equal(badAction.kind, 'error');
});

test('a field that would break the framing is rejected', async () => {
  await assert.rejects(bridge.ask('a\tb', none, none, false), /tab or a line break/);
  await assert.rejects(bridge.ask('a', `${none}\n`, none, false), /tab or a line break/);
});

test('gives 1,000 answers in order', async () => {
  const single = await Promise.all(states.map((state) => bridge.ask(state, none, none, false)));
  const order: number[] = [];

  const answers = await Promise.all(
    Array.from({ length: 1000 }, async (_, index) => {
      const answer = await bridge.ask(states[index % states.length], none, none, false);
      order.push(index);
      return answer;
    }),
  );

  assert.deepEqual(order, Array.from({ length: 1000 }, (_, index) => index));
  answers.forEach((answer, index) => assert.deepEqual(answer, single[index % states.length]));
});

test('a proxy without a fault does not change the answers', async () => {
  const clean = await startProxy('');

  const answer = await clean.ask(battle, none, none, true);

  assert.deepEqual(answer, await bridge.ask(battle, none, none, true));
});

const faults: [string, EngineAnswer][] = [
  ['panic', { kind: 'panic', message: 'proxy panic @ src/proxy.rs:1' }],
  ['crash', { kind: 'crash', message: 'ended with exit code 70' }],
  ['garbage', { kind: 'crash', message: 'sent an unreadable answer' }],
  ['hang', { kind: 'timeout', message: 'no answer in 3000 ms' }],
];

for (const [fault, expected] of faults) {
  test(`${fault}: only the faulty request fails and the rest are answered`, async () => {
    const faulty = await startProxy(fault, states[3], 3000);
    const requests = [states[2], states[3], states[4], states[5]];

    const answers = await Promise.all(requests.map((state) => faulty.ask(state, none, none, false)));
    const later = await faulty.ask(states[6], none, none, false);

    assert.deepEqual(answers[1], expected);
    for (const answer of [answers[0], answers[2], answers[3], later]) expectOk(answer);
  });
}

test('a decision with too many branches is stopped by its work, not by the clock', async () => {
  const state = readFileSync(new URL('./support/population-bomb-state.txt', import.meta.url), 'utf8').trim();

  const answer = await bridge.ask(state, 'sleeppowder,1;risingvoltage,0', 'populationbomb,0;overheat,1', false);
  const later = await bridge.ask(battle, none, none, false);

  assert.deepEqual(answer, { kind: 'timeout', message: 'too many branches' });
  expectOk(later);
});

test('a request after a crash restarts the engine', async () => {
  const faulty = await startProxy('crash', states[3]);

  const crashed = await faulty.ask(states[3], none, none, false);
  const answer = await faulty.ask(states[2], none, none, false);

  assert.equal(crashed.kind, 'crash');
  expectOk(answer);
});

for (const fault of ['remove-option', 'change-outcome', 'move-probability']) {
  test(`${fault}: the proxy alters a readable answer`, async () => {
    const actions = await legalActions(battle);
    const real = expectOk(await bridge.ask(battle, ...actions, true));
    const faulty = await startProxy(fault);

    const altered = expectOk(await faulty.ask(battle, ...actions, true));

    assert.equal(altered.branches.length, real.branches.length);
    assert.equal(altered.options[0].length, real.options[0].length - (fault === 'remove-option' ? 1 : 0));
    altered.branches.forEach(([percentage, state], index) => {
      const [realPercentage, realState] = real.branches[index];
      assert.equal(state !== realState, fault === 'change-outcome');
      assert.equal(percentage !== realPercentage, fault === 'move-probability' && index < 2);
    });
    if (fault === 'change-outcome') {
      expectOk(await bridge.ask(altered.branches[0][1], none, none, false));
    }
  });
}

test('a program that cannot start or does not speak the protocol is rejected', async () => {
  await assert.rejects(startBridge(`${executable}.missing`), /cannot start the engine bridge/);
  await assert.rejects(
    startBridge(fileURLToPath(new URL('../src/types.ts', import.meta.url))),
    /cannot start the engine bridge: ended with exit code 0/,
  );
});

test('a closed bridge rejects pending and new requests', async () => {
  const closing = await startBridge(executable);
  const pending = assert.rejects(closing.ask(battle, none, none, false), /closed/);

  await closing.close();

  await pending;
  await assert.rejects(closing.ask(battle, none, none, false), /closed/);
});

test('the engine process answers everything and ends when its input closes', async () => {
  const child = spawn(executable, { stdio: ['pipe', 'pipe', 'inherit'] });
  let output = '';
  child.stdout.setEncoding('utf8').on('data', (chunk: string) => {
    output += chunk;
  });

  child.stdin.end(`\xff\n\n1\t${battle}\t${none}\t${none}\t0\r\n`, 'latin1');
  const [code] = await once(child, 'close');

  const lines = output.trimEnd().split('\n').map((line) => JSON.parse(line));
  assert.equal(code, 0);
  assert.deepEqual(lines[0], { protocol: 1, features: ['champions', 'doubles'] });
  assert.match(lines[1].error, /request has 1 fields/);
  assert.equal(lines[2].id, '1');
  assert.equal(lines.length, 3);
});
