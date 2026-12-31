import { appendFileSync, existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { runCommand } from '../../src/cli.ts';
import { COMMIT, HASH } from './battles.ts';
import { InputError } from '../../src/types.ts';
import type { BattleInput, BattleResult, CompareOptions, Divergence, PokemonSet } from '../../src/types.ts';

const marks = process.env.FAKE_MARKS ?? '';

function divergenceAt(decision: number, signature: string): Divergence {
  return { kind: 'outcome', signature, decision, turn: decision + 1, detail: { before: 'state', after: 'state' } };
}

function die(): never {
  process.kill(process.pid, 'SIGKILL');
  throw new Error('unreachable');
}

async function compareBattle(battle: BattleInput, _bridge: unknown, options: CompareOptions): Promise<BattleResult> {
  const number = Number(battle.id.replace(/\D/g, ''));
  await wait(battle.id.startsWith('slow') ? 200 : (number * 7) % 13);
  if (battle.id.startsWith('die-always')) die();
  if (battle.id.startsWith('die-once')) {
    const mark = join(marks, battle.id);
    if (!existsSync(mark)) {
      writeFileSync(mark, '');
      die();
    }
  }
  if (battle.id.startsWith('throw')) throw new Error('Showdown exception');
  const divergences: Divergence[] = [];
  const failures = battle.id.startsWith('failing') ? 2 : 0;
  for (let decision = 0; decision < failures; decision++) {
    divergences.push({ ...divergenceAt(decision, 'engine-error: bad item'), kind: 'engine-error' });
  }
  if (battle.id.startsWith('noisy')) divergences.push(divergenceAt(2, 'outcome: rare'), divergenceAt(0, 'outcome: rare'));
  if (number % 3 === 0) divergences.push(divergenceAt(1, 'outcome: common'), divergenceAt(1, 'outcome: common'));
  return {
    id: battle.id,
    pathDigest: `path of ${battle.id}`,
    decisions: battle.decisions ?? [
      ['move 1', 'move 1'],
      ['move 1', null],
      [null, 'switch 2'],
    ],
    turns: 3,
    ended: number % 2 === 0,
    stats: {
      leaves: options.leafBudget,
      unexploredMass: 0.1 / (number + 1),
      probabilityChecks: 3,
      inconclusiveChecks: 1,
      comparedDecisions: 3 - failures,
      uncomparedDecisions: failures,
    },
    divergences: divergences.filter(
      ({ decision }) => options.onlyDecision === undefined || options.onlyDecision === decision,
    ),
    inconclusiveDecisions: [],
    inconclusiveDecisions: [2],
    comparatorErrors: [],
  };
}

async function startBridge(executable: string) {
  if (process.env.FAKE_BRIDGE === 'broken') throw new Error(`cannot start ${executable}`);
  if (marks !== '') appendFileSync(join(marks, 'pids'), `${process.pid}\n`);
  return {
    ask: async () => ({ kind: 'error' as const, message: 'fake' }),
    close: async () => {},
  };
}

const teamRules = {
  Dex: { formats: { get: (id: string) => ({ exists: id === 'fakeformat', effectType: 'Format' }) } },
  TeamValidator: {
    get: () => ({
      validateTeam(team: PokemonSet[]) {
        const illegal = team.some(({ species }) => species === 'Missingno');
        team.length = 0;
        return illegal ? ['Missingno is illegal'] : null;
      },
    }),
  },
};

process.exitCode = await runCommand(process.argv.slice(2), {
  compare: async () => ({ compareBattle, DEFAULT_LEAF_BUDGET: 8 }),
  bridge: async () => ({ startBridge }),
  showdown: async () => ({
    showdown: () => teamRules,
    showdownCommit: () => process.env.FAKE_COMMIT ?? COMMIT,
    comparatorHash: () => process.env.FAKE_COMPARATOR ?? HASH,
  }),
  generate: async () => ({
    generate: async (argv) => {
      if (argv[1] === '0') throw new InputError('generate: --count is invalid');
      console.log(argv.join(' '));
      return 0;
    },
  }),
});
