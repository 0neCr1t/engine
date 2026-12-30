import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { generate } from '../src/generate.ts';
import { showdown } from '../src/showdown.ts';
import { InputError } from '../src/types.ts';
import type { BattlesFile, PokemonSet } from '../src/types.ts';

const FORMAT = 'gen9championsvgc2026regmd';
const PR_SUITE = join(import.meta.dirname, '../suites/pr.json');
const FULL_COUNT = '30';
const SLOW = { timeout: 120_000 };
const RAIN_ABILITIES = ['Drizzle', 'Dry Skin', 'Hydration', 'Rain Dish', 'Swift Swim'];

let directory: string;
let full: { text: string; file: BattlesFile; coverage: any };

async function run(name: string, ...argv: string[]) {
  const out = join(directory, `${name}.json`);
  const coverage = join(directory, `${name}.coverage.json`);
  assert.equal(await generate(['--out', out, '--coverage', coverage, ...argv]), 0);
  const text = readFileSync(out, 'utf8');
  const coverageText = readFileSync(coverage, 'utf8');
  return { text, coverageText, file: JSON.parse(text) as BattlesFile, coverage: JSON.parse(coverageText) };
}

function assertLegal({ battles }: BattlesFile) {
  for (const battle of battles) {
    const validator = showdown().TeamValidator.get(battle.format);
    for (const team of battle.teams) {
      assert.equal(validator.validateTeam(structuredClone(team)), null, battle.id);
    }
  }
}

function presentIds(file: BattlesFile): Record<string, Set<string>> {
  const { Dex, toID } = showdown();
  const dex = Dex.forFormat(Dex.formats.get(FORMAT));
  const sets: PokemonSet[] = file.battles.flatMap((battle) => battle.teams.flat());
  const megaAbilities = sets
    .map((set) => dex.items.get(set.item).megaStone?.[set.species])
    .filter((mega) => mega !== undefined)
    .map((mega) => dex.species.get(mega).abilities[0]);
  return {
    moves: new Set(sets.flatMap((set) => set.moves.map(toID))),
    items: new Set(sets.map((set) => toID(set.item))),
    abilities: new Set([...sets.map((set) => set.ability), ...megaAbilities].map(toID)),
  };
}

before(async () => {
  directory = mkdtempSync(join(tmpdir(), 'parity-generate-'));
  full = await run('full', '--count', FULL_COUNT, '--seed', '1');
}, SLOW);

after(() => rmSync(directory, { recursive: true, force: true }));

test('the same arguments give the same bytes', SLOW, async () => {
  const one = await run('one', '--count', '3', '--seed', '7');
  const two = await run('two', '--count', '3', '--seed', '7');
  const other = await run('other', '--count', '3', '--seed', '8');

  assert.equal(one.text, two.text);
  assert.equal(one.coverageText, two.coverageText);
  assert.notEqual(one.text, other.text);
});

test('a longer file starts with the battles of a shorter one', SLOW, async () => {
  const short = await run('short', '--count', '3', '--seed', '1');

  assert.deepEqual(short.file.battles, full.file.battles.slice(0, 3));
});

test('every team is legal and leaves nothing for the validator to change', SLOW, () => {
  assertLegal(full.file);
  const validator = showdown().TeamValidator.get(FORMAT);
  for (const team of full.file.battles.flatMap((battle) => battle.teams)) {
    const validated = structuredClone(team);
    validator.validateTeam(validated);
    for (const [index, set] of team.entries()) assert.deepEqual({ ...validated[index], ...set }, validated[index]);
  }
});

test('names are unique inside a team', SLOW, () => {
  for (const team of full.file.battles.flatMap((battle) => battle.teams)) {
    assert.equal(new Set(team.map((set) => set.name)).size, team.length);
  }
});

test('every coverable move, item and ability is present and the report agrees with the teams', SLOW, () => {
  const present = presentIds(full.file);

  assert.equal(full.coverage.usedInBattle, 'unknown: the generator does not play the battles');
  assert.ok(full.coverage.completeAfterBattle <= Number(FULL_COUNT));
  for (const kind of ['moves', 'items', 'abilities']) {
    const gaps = full.coverage.uncovered.filter((gap: any) => gap.kind === kind);
    assert.equal(full.coverage.presentInTeam[kind].present, present[kind].size);
    assert.equal(full.coverage.presentInTeam[kind].legal, present[kind].size + gaps.length);
    for (const gap of gaps) assert.ok(!present[kind].has(gap.id), gap.id);
  }
});

test('elements reported without a legal species have none in the format data', SLOW, () => {
  const { Dex, toID } = showdown();
  const dex = Dex.forFormat(Dex.formats.get(FORMAT));
  const startingSpecies = dex.species.all().filter((species: any) => !species.isNonstandard && !species.battleOnly);
  const legalSpecies = startingSpecies.filter((species: any) => !species.tags.includes('Mythical') && !species.tags.includes('Restricted Legendary'));
  const available = new Set(
    legalSpecies.flatMap((species: any) => [...dex.species.getMovePool(species.id), ...Object.values<string>(species.abilities).map(toID)]),
  );

  assert.ok(full.coverage.uncovered.length > 0);
  for (const gap of full.coverage.uncovered) {
    assert.equal(gap.reason, 'no legal species');
    assert.ok(!available.has(gap.id), gap.id);
  }
});

test('a short file reports what it did not reach', SLOW, async () => {
  const { coverage } = await run('gaps', '--count', '1', '--seed', '1');

  assert.equal(coverage.completeAfterBattle, null);
  assert.ok(coverage.uncovered.some((gap: any) => gap.reason === 'not reached with this count'));
});

test('a Rain Dance user shares a team with a Pokemon whose ability needs rain', SLOW, () => {
  const teams = full.file.battles.flatMap((battle) => battle.teams);

  const together = teams.filter((team) =>
    team.some((setter) => setter.moves.includes('Rain Dance') && team.some((set) => set !== setter && RAIN_ABILITIES.includes(set.ability))),
  );

  assert.ok(together.length > 0);
});

test('options reach the battles', SLOW, async () => {
  const { file } = await run('options', '--count', '2', '--seed', '1', '--id-prefix', 'x.y', '--max-turns', '5', '--format', 'gen9championsvgc2026regmc');

  assert.deepEqual(
    file.battles.map(({ id, maxTurns, format }) => ({ id, maxTurns, format })),
    ['x.y-0001', 'x.y-0002'].map((id) => ({ id, maxTurns: 5, format: 'gen9championsvgc2026regmc' })),
  );
  for (const { seed } of file.battles) assert.match(seed, /^\d+,\d+,\d+,\d+$/);
  assertLegal(file);
});

test('the pull request suite is legal and small', SLOW, () => {
  const text = readFileSync(PR_SUITE, 'utf8');

  assert.ok(Buffer.byteLength(text) < 2_000_000);
  assertLegal(JSON.parse(text));
});

test('wrong arguments are input errors that name the argument', SLOW, async () => {
  const out = join(directory, 'never.json');
  const valid = ['--out', out, '--count', '1', '--seed', '1'];
  const cases: [string[], RegExp][] = [
    [['--count', '1', '--seed', '1'], /--out/],
    [['--out', out, '--seed', '1'], /--count/],
    [['--out', out, '--count', '1'], /--seed/],
    [['--out', out, '--count', '0', '--seed', '1'], /--count/],
    [['--out', out, '--count', '1e3', '--seed', '1'], /--count/],
    [['--out', out, '--count', '1', '--seed', '1.5'], /--seed/],
    [[...valid, '--max-turns', '101'], /--max-turns/],
    [[...valid, '--id-prefix', 'a/b'], /--id-prefix/],
    [[...valid, '--id-prefix', 'a'.repeat(60)], /--id-prefix/],
    [[...valid, '--format', 'nope'], /unknown format "nope"/],
    [[...valid, '--format', 'gen9championsrandomdoublesbattle'], /does not take teams/],
    [[...valid, '--unknown'], /--unknown/],
    [[...valid, 'extra'], /extra/],
    [['--out', join(directory, 'missing', 'x.json'), '--count', '1', '--seed', '1'], /--out: ENOENT/],
  ];

  for (const [argv, message] of cases) {
    await assert.rejects(generate(argv), (error: Error) => error instanceof InputError && message.test(error.message), argv.join(' '));
  }
});
