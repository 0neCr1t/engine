import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { findTeamProblems, parseBattles, readBattles, summarizeSuite } from '../src/battles.ts';
import { InputError } from '../src/types.ts';
import { makeBattle } from './support/battles.ts';

function fileWith(battle: unknown): string {
  return JSON.stringify({ schemaVersion: 1, battles: [battle] });
}

function changed(path: (string | number)[], value: unknown): string {
  const battle = structuredClone(makeBattle('b-1')) as unknown;
  const parent = path.slice(0, -1).reduce((node: any, key) => node[key], battle);
  const key = path[path.length - 1];
  if (value === undefined) delete parent[key];
  else parent[key] = value;
  return fileWith(battle);
}

function assertInputError(text: string, message: string | RegExp): void {
  assert.throws(
    () => parseBattles(text),
    (error) => {
      assert.ok(error instanceof InputError);
      if (typeof message === 'string') assert.equal(error.message, message);
      else assert.match(error.message, message);
      return true;
    },
  );
}

test('a complete battle keeps every field', () => {
  const battle = { ...makeBattle('b-1'), maxTurns: 5, decisions: [['team 1234', 'team 2143'], ['move 1 2, switch 3', null]] };

  const parsed = parseBattles(fileWith(battle));

  assert.deepEqual(parsed, { schemaVersion: 1, battles: [battle] });
});

const STATS = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };

const invalidFields: [string, (string | number)[], unknown, string][] = [
  ['missing seed', ['seed'], undefined, 'battle "b-1": missing key "seed"'],
  ['missing id', ['id'], undefined, 'battles[0]: missing key "id"'],
  ['bad id', ['id'], 'a b', 'battles[0]: id: must have 1 to 64 letters, digits, dots, underscores or hyphens'],
  ['unknown key', ['extra'], 1, 'battle "b-1": unknown key "extra"'],
  ['format type', ['format'], 9, 'battle "b-1": format: must have 1 to 64 lowercase letters or digits'],
  ['format rules', ['format'], 'gen9@@@rule', 'battle "b-1": format: must have 1 to 64 lowercase letters or digits'],
  [
    'seed out of range',
    ['seed'],
    '1,2,3,65536',
    'battle "b-1": seed: must be four integers between 0 and 65535 separated by commas',
  ],
  ['seed type', ['seed'], [1, 2, 3, 4], 'battle "b-1": seed: must be four integers between 0 and 65535 separated by commas'],
  ['maxTurns', ['maxTurns'], 101, 'battle "b-1": maxTurns: must be an integer between 1 and 100'],
  ['maxTurns fraction', ['maxTurns'], 1.5, 'battle "b-1": maxTurns: must be an integer between 1 and 100'],
  ['teams type', ['teams'], {}, 'battle "b-1": teams: must be a list'],
  ['one team', ['teams'], [[]], 'battle "b-1": teams: must have between 2 and 2 elements'],
  ['empty team', ['teams', 1], [], 'battle "b-1": teams[1]: must have between 1 and 6 elements'],
  ['set type', ['teams', 0, 0], null, 'battle "b-1": teams[0][0]: must be an object'],
  ['set unknown key', ['teams', 0, 0, 'shiny'], true, 'battle "b-1": teams[0][0]: unknown key "shiny"'],
  ['species missing', ['teams', 0, 0, 'species'], undefined, 'battle "b-1": teams[0][0]: missing key "species"'],
  ['species empty', ['teams', 0, 0, 'species'], '', 'battle "b-1": teams[0][0].species: must have between 1 and 64 characters'],
  ['long name', ['teams', 0, 0, 'name'], 'a'.repeat(65), 'battle "b-1": teams[0][0].name: must have between 1 and 64 characters'],
  ['control character', ['teams', 0, 0, 'name'], 'a\tb', 'battle "b-1": teams[0][0].name: must not contain control characters'],
  [
    'repeated name',
    ['teams', 0],
    [makeBattle('x').teams[0][0], makeBattle('x').teams[0][0]],
    'battle "b-1": teams[0][1].name: is repeated in the team',
  ],
  ['no moves', ['teams', 0, 0, 'moves'], [], 'battle "b-1": teams[0][0].moves: must have between 1 and 4 elements'],
  ['move type', ['teams', 0, 0, 'moves', 0], 1, 'battle "b-1": teams[0][0].moves[0]: must be a string'],
  ['stat missing', ['teams', 0, 0, 'evs', 'hp'], undefined, 'battle "b-1": teams[0][0].evs: missing key "hp"'],
  ['stat range', ['teams', 0, 0, 'ivs'], { ...STATS, spe: 32 }, 'battle "b-1": teams[0][0].ivs.spe: must be an integer between 0 and 31'],
  ['level', ['teams', 0, 0, 'level'], '50', 'battle "b-1": teams[0][0].level: must be an integer between 1 and 100'],
  ['gender', ['teams', 0, 0, 'gender'], '', 'battle "b-1": teams[0][0].gender: must be "M", "F" or "N"'],
  ['decisions type', ['decisions'], 'move 1', 'battle "b-1": decisions: must be a list'],
  ['decision size', ['decisions'], [['move 1']], 'battle "b-1": decisions[0]: must have between 2 and 2 elements'],
  ['choice type', ['decisions'], [['move 1', 2]], 'battle "b-1": decisions[0][1]: must be a string'],
  ['many decisions', ['decisions'], Array(1001).fill([null, null]), 'battle "b-1": decisions: must have between 0 and 1000 elements'],
];

for (const [name, path, value, message] of invalidFields) {
  test(`field error: ${name}`, () => assertInputError(changed(path, value), message));
}

const invalidFiles: [string, string, string][] = [
  ['empty', '', 'battles file: is not valid JSON'],
  ['truncated', fileWith(makeBattle('b-1')).slice(0, -1), 'battles file: is not valid JSON'],
  ['trailing text', `${fileWith(makeBattle('b-1'))}]`, 'battles file: is not valid JSON'],
  ['list', '[]', 'battles file: must be an object'],
  ['no version', JSON.stringify({ battles: [makeBattle('b-1')] }), 'battles file: missing key "schemaVersion"'],
  ['no battles', '{"schemaVersion":1}', 'battles file: missing key "battles"'],
  ['empty battles', '{"schemaVersion":1,"battles":[]}', 'battles: must have between 1 and 1000000 elements'],
  ['object as battles', '{"schemaVersion":1,"battles":{"a":1}}', 'battles: must be a list'],
  ['unknown list', '{"schemaVersion":1,"extra":[{"a":[1]}],"battles":[]}', 'battles file: unknown key "extra"'],
  ['comma at the end', `{"schemaVersion":1,"battles":[${JSON.stringify(makeBattle('b-1'))},]}`, 'battles file: is not valid JSON'],
  ['missing comma', '{"schemaVersion":1,"battles":[{}{}]}', 'battles file: is not valid JSON'],
  ['wrong closing bracket', '{"schemaVersion":1,"battles":[{]]}', 'battles file: is not valid JSON'],
  ['two lists', '{"schemaVersion":1,"battles":[],"battles":[]}', 'battles file: has "battles" more than once'],
  ['long content outside', `{"schemaVersion":1,"x":"${'x'.repeat(17 * 1024 ** 2)}"}`, 'battles file: has too much content outside the battles'],
  ['long battle', `{"schemaVersion":1,"battles":["${'x'.repeat(17 * 1024 ** 2)}`, 'battles[0]: is too long'],
  ['other version', '{"schemaVersion":2,"battles":[{}]}', 'schemaVersion: must be 1'],
  ['unknown key', '{"schemaVersion":1,"extra":1,"battles":[]}', 'battles file: unknown key "extra"'],
  ['number as battle', '{"schemaVersion":1,"battles":[1]}', 'battles[0]: must be an object'],
  ['list as battle', '{"schemaVersion":1,"battles":[[]]}', 'battles[0]: must be an object'],
];

for (const [name, text, message] of invalidFiles) {
  test(`file error: ${name}`, () => assertInputError(text, message));
}

test('duplicated ids are rejected', () => {
  const text = JSON.stringify({ schemaVersion: 1, battles: [makeBattle('b-1'), makeBattle('b-1')] });

  assertInputError(text, 'battle "b-1": id: is duplicated');
});

test('__proto__ and inherited names are ordinary unknown or missing keys', () => {
  const battle = JSON.stringify(makeBattle('b-1'));

  assertInputError(fileWith(0).replace('0', battle.replace('{', '{"__proto__":{"id":"x"},')), 'battle "b-1": unknown key "__proto__"');
  assertInputError(fileWith(0).replace('0', battle.replace('"evs":{', '"evs":{"__proto__":1,')), /unknown key "__proto__"$/);
  assertInputError(fileWith(0).replace('0', '{"__proto__":{"id":"x"}}'), 'battles[0]: unknown key "__proto__"');
  assertInputError(changed(['constructor'], 1), 'battle "b-1": unknown key "constructor"');
});

test('the hash of a suite ignores line endings and indentation, but not the content', () => {
  const directory = mkdtempSync(join(tmpdir(), 'parity-test-'));
  try {
    const file = { schemaVersion: 1, battles: [makeBattle('b-1'), makeBattle('b-2')] };
    const indented = JSON.stringify(file, null, 2);
    const hashOf = (text: string) => {
      const path = join(directory, 'battles.json');
      writeFileSync(path, text);
      return summarizeSuite(path).hash;
    };

    const hash = hashOf(indented);

    assert.equal(hashOf(indented.replaceAll('\n', '\r\n')), hash);
    assert.equal(hashOf(JSON.stringify(file)), hash);
    assert.notEqual(hashOf(indented.replace('1,2,3,4', '1,2,3,5')), hash);
  } finally {
    rmSync(directory, { recursive: true });
  }
});

test('any layout gives the same battles, also when a chunk ends inside a battle', () => {
  const directory = mkdtempSync(join(tmpdir(), 'parity-test-'));
  try {
    const battles = Array.from({ length: 3000 }, (_, index) => makeBattle(`b-${index}`));
    battles[1500].teams[0][0].name = 'é"\\],{[€';
    const compact = JSON.stringify(battles);
    const layouts = {
      compact: `{"schemaVersion":1,"battles":${compact}}`,
      indented: JSON.stringify({ schemaVersion: 1, battles }, null, 2).replaceAll('\n', '\r\n'),
      versionLast: `\t{ "battles" : ${compact} , "schemaVersion" : 1 }\n`,
      escapedKey: `{"schemaVersion":1,"\\u0062attles":${compact}}`,
    };

    for (const [name, text] of Object.entries(layouts)) {
      const path = join(directory, `${name}.json`);
      writeFileSync(path, text);

      assert.deepEqual([...readBattles(path)].map(({ battle }) => battle), battles, name);
      assert.deepEqual(parseBattles(text).battles, battles, name);
    }
    const some = [...readBattles(join(directory, 'compact.json'), (index) => index === 7 || index === 2999)];
    assert.deepEqual(some, [{ index: 7, battle: battles[7] }, { index: 2999, battle: battles[2999] }]);
  } finally {
    rmSync(directory, { recursive: true });
  }
});

test('team problems name the battle and the team and do not change the battle', () => {
  const battle = makeBattle('b-1');
  const rules = {
    Dex: { formats: { get: (id: string) => ({ exists: id !== 'none', effectType: id === 'rule' ? 'Rule' : 'Format' }) } },
    TeamValidator: {
      get: () => ({
        validateTeam: (team: { name: string }[]) => {
          const [{ name }] = team.splice(0);
          return name === 'B' ? ['B is banned'] : null;
        },
      }),
    },
  };

  assert.deepEqual(findTeamProblems(battle, rules), ['battle "b-1": teams[1]: B is banned']);
  assert.deepEqual(battle, makeBattle('b-1'));
  for (const format of ['none', 'rule']) {
    const problem = `battle "b-1": format: "${format}" does not exist in Showdown`;
    assert.deepEqual(findTeamProblems(makeBattle('b-1', format), rules), [problem]);
  }
});
