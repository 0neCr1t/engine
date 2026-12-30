import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { InputError } from './types.ts';
import type { BattleInput, BattlesFile, Choice, DecisionPair, PokemonSet, StatTable } from './types.ts';

const MAX_FILE_BYTES = 256 * 1024 ** 2;
const MAX_BATTLES = 100_000;
const MAX_DECISIONS = 1000;
const MAX_CHOICE_LENGTH = 200;
const MAX_NAME_LENGTH = 64;

const BATTLE_ID = /^[A-Za-z0-9._-]{1,64}$/;
const FORMAT_ID = /^[a-z0-9]{1,64}$/;
const SEED = /^\d{1,5}(,\d{1,5}){3}$/;
const CONTROL_CHARACTER = /\p{Cc}/u;

const STATS = ['hp', 'atk', 'def', 'spa', 'spd', 'spe'] as const;
const SET_KEYS = ['name', 'species', 'ability', 'item', 'moves', 'nature', 'evs', 'ivs', 'level', 'gender'];

export interface TeamRules {
  Dex: { formats: { get(id: string): { exists: boolean; effectType: string } } };
  TeamValidator: { get(format: string): { validateTeam(team: PokemonSet[]): string[] | null } };
}

function fail(path: string, problem: string): never {
  throw new InputError(`${path}: ${problem}`);
}

export function readObject(
  value: unknown,
  path: string,
  required: readonly string[],
  optional: readonly string[] = [],
): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) fail(path, 'must be an object');
  for (const key of Object.keys(value)) {
    if (!required.includes(key) && !optional.includes(key)) {
      fail(path, `unknown key ${JSON.stringify(key.slice(0, MAX_NAME_LENGTH))}`);
    }
  }
  for (const key of required) {
    if (!Object.hasOwn(value, key)) fail(path, `missing key "${key}"`);
  }
  return value as Record<string, unknown>;
}

function readList(value: unknown, path: string, min: number, max: number): unknown[] {
  if (!Array.isArray(value)) fail(path, 'must be a list');
  if (value.length < min || value.length > max) fail(path, `must have between ${min} and ${max} elements`);
  return value;
}

function readText(value: unknown, path: string, min: number, max: number): string {
  if (typeof value !== 'string') fail(path, 'must be a string');
  if (value.length < min || value.length > max) fail(path, `must have between ${min} and ${max} characters`);
  if (CONTROL_CHARACTER.test(value)) fail(path, 'must not contain control characters');
  return value;
}

function readInteger(value: unknown, path: string, min: number, max: number): number {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > max) {
    fail(path, `must be an integer between ${min} and ${max}`);
  }
  return value;
}

function readStats(value: unknown, path: string, max: number): StatTable {
  const source = readObject(value, path, STATS);
  return Object.fromEntries(
    STATS.map((stat) => [stat, readInteger(source[stat], `${path}.${stat}`, 0, max)]),
  ) as unknown as StatTable;
}

function readSet(value: unknown, path: string): PokemonSet {
  const source = readObject(value, path, SET_KEYS);
  const name = (key: string, min: number) => readText(source[key], `${path}.${key}`, min, MAX_NAME_LENGTH);
  const { gender } = source;
  if (gender !== 'M' && gender !== 'F' && gender !== 'N') fail(`${path}.gender`, 'must be "M", "F" or "N"');
  return {
    name: name('name', 1),
    species: name('species', 1),
    ability: name('ability', 1),
    item: name('item', 0),
    moves: readList(source.moves, `${path}.moves`, 1, 4).map((move, index) =>
      readText(move, `${path}.moves[${index}]`, 1, MAX_NAME_LENGTH),
    ),
    nature: name('nature', 1),
    evs: readStats(source.evs, `${path}.evs`, 255),
    ivs: readStats(source.ivs, `${path}.ivs`, 31),
    level: readInteger(source.level, `${path}.level`, 1, 100),
    gender,
  };
}

function readTeam(value: unknown, path: string): PokemonSet[] {
  const team = readList(value, path, 1, 6).map((set, index) => readSet(set, `${path}[${index}]`));
  team.forEach(({ name }, index) => {
    if (team.findIndex((set) => set.name === name) !== index) fail(`${path}[${index}].name`, 'is repeated in the team');
  });
  return team;
}

function readChoice(value: unknown, path: string): Choice {
  return value === null ? null : readText(value, path, 1, MAX_CHOICE_LENGTH);
}

function readDecision(value: unknown, path: string): DecisionPair {
  const pair = readList(value, path, 2, 2);
  return [readChoice(pair[0], `${path}[0]`), readChoice(pair[1], `${path}[1]`)];
}

function readSeed(value: unknown, path: string): string {
  if (typeof value !== 'string' || !SEED.test(value) || value.split(',').some((part) => Number(part) > 65535)) {
    fail(path, 'must be four integers between 0 and 65535 separated by commas');
  }
  return value;
}

export function readBattle(value: unknown, position: string): BattleInput {
  const id = typeof value === 'object' && value !== null && Object.hasOwn(value, 'id') && (value as { id: unknown }).id;
  const label = typeof id === 'string' && BATTLE_ID.test(id) ? `battle "${id}"` : position;
  const source = readObject(value, label, ['id', 'format', 'seed', 'teams'], ['maxTurns', 'decisions']);
  if (typeof id !== 'string' || !BATTLE_ID.test(id)) {
    fail(`${label}: id`, 'must have 1 to 64 letters, digits, dots, underscores or hyphens');
  }
  if (typeof source.format !== 'string' || !FORMAT_ID.test(source.format)) {
    fail(`${label}: format`, 'must have 1 to 64 lowercase letters or digits');
  }
  const seed = readSeed(source.seed, `${label}: seed`);
  const teams = readList(source.teams, `${label}: teams`, 2, 2);
  const battle: BattleInput = {
    id,
    format: source.format,
    seed,
    teams: [readTeam(teams[0], `${label}: teams[0]`), readTeam(teams[1], `${label}: teams[1]`)],
  };
  if (Object.hasOwn(source, 'maxTurns')) battle.maxTurns = readInteger(source.maxTurns, `${label}: maxTurns`, 1, 100);
  if (Object.hasOwn(source, 'decisions')) {
    battle.decisions = readList(source.decisions, `${label}: decisions`, 0, MAX_DECISIONS).map((pair, index) =>
      readDecision(pair, `${label}: decisions[${index}]`),
    );
  }
  return battle;
}

export function parseJson(text: string, path: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    fail(path, 'is not valid JSON');
  }
}

export function parseBattles(text: string): BattlesFile {
  const root = readObject(parseJson(text, 'battles file'), 'battles file', ['schemaVersion', 'battles']);
  if (root.schemaVersion !== 1) fail('schemaVersion', 'must be 1');
  const ids = new Set<string>();
  const battles = readList(root.battles, 'battles', 1, MAX_BATTLES).map((value, index) => {
    const battle = readBattle(value, `battles[${index}]`);
    if (ids.has(battle.id)) fail(`battle "${battle.id}": id`, 'is duplicated');
    ids.add(battle.id);
    return battle;
  });
  return { schemaVersion: 1, battles };
}

export function readTextFile(file: string, maxBytes: number): string {
  if (statSync(file).size > maxBytes) throw new InputError(`${file}: is larger than ${maxBytes / 1024 ** 2} MiB`);
  return readFileSync(file, 'utf8');
}

export function readBattles(file: string): BattleInput[] {
  return parseBattles(readTextFile(file, MAX_FILE_BYTES)).battles;
}

export function hashSuite(battles: BattleInput[]): string {
  const hash = createHash('sha256');
  for (const battle of battles) hash.update(`${JSON.stringify(battle)}\n`);
  return hash.digest('hex');
}

export function findTeamProblems(battle: BattleInput, { Dex, TeamValidator }: TeamRules): string[] {
  const format = Dex.formats.get(battle.format);
  if (!format.exists || format.effectType !== 'Format') {
    return [`battle "${battle.id}": format: "${battle.format}" does not exist in Showdown`];
  }
  const validator = TeamValidator.get(battle.format);
  return battle.teams.flatMap((team, index) =>
    (validator.validateTeam(structuredClone(team)) ?? []).map(
      (problem) => `battle "${battle.id}": teams[${index}]: ${problem}`,
    ),
  );
}
