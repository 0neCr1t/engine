import { closeSync, openSync, writeSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { showdown } from './showdown.ts';
import { InputError } from './types.ts';
import type { BattleInput, PokemonSet, StatTable } from './types.ts';

const DEFAULT_FORMAT = 'gen9championsvgc2026regmd';
const MAX_COUNT = 1_000_000;
const MAX_TURNS = 100;
const MAX_ID_LENGTH = 64;
const MAX_MOVES = 4;
const DRAFTS_PER_SET = 12;
const TEAM_ATTEMPTS = 50;

type Kind = 'moves' | 'items' | 'abilities';
type Prng = { random(limit: number): number; sample<T>(items: T[]): T; shuffle<T>(items: T[]): void };

interface Element {
  kind: Kind;
  id: string;
  name: string;
  damaging: boolean;
  uses: number;
  carriers: Fixed[];
  rejection?: string;
}

interface Species {
  name: string;
  base: string;
  genders: PokemonSet['gender'][];
  abilities: Element[];
  items: Element[];
  moves: Element[];
  megaAbilities: Map<Element, Element>;
}

interface Fixed {
  species: Species;
  element: Element;
}

interface Theme {
  setter: Element;
  partners: Element[];
  uses: number;
}

interface Member {
  species: Species;
  set: PokemonSet;
  item: Element;
  elements: Element[];
}

interface Pool {
  format: string;
  validator: any;
  teamSize: number;
  level: number;
  statLimit: number;
  statTotal: number;
  natures: string[];
  elements: Element[];
  coverable: Element[];
  themes: Theme[];
}

interface Options {
  out: string;
  count: number;
  seed: number;
  format: string;
  idPrefix: string;
  maxTurns?: number;
  coverage?: string;
}

function integer(name: string, text: string | undefined, minimum: number, maximum: number): number {
  const value = Number(text);
  if (!/^\d+$/.test(text ?? '') || value < minimum || value > maximum) {
    throw new InputError(`generate: --${name} must be an integer from ${minimum} to ${maximum}`);
  }
  return value;
}

function parseOptions(argv: string[]): Options {
  let values;
  try {
    values = parseArgs({
      args: argv,
      options: {
        out: { type: 'string' },
        count: { type: 'string' },
        seed: { type: 'string' },
        format: { type: 'string', default: DEFAULT_FORMAT },
        'id-prefix': { type: 'string', default: 'battle' },
        'max-turns': { type: 'string' },
        coverage: { type: 'string' },
      },
    }).values;
  } catch (error) {
    throw new InputError(`generate: ${(error as Error).message}`);
  }
  if (!values.out) throw new InputError('generate: --out is required');
  const count = integer('count', values.count, 1, MAX_COUNT);
  const idPrefix = values['id-prefix'];
  if (!/^[A-Za-z0-9._-]+$/.test(idPrefix) || battleId(idPrefix, count).length > MAX_ID_LENGTH) {
    throw new InputError(`generate: --id-prefix must use A-Z a-z 0-9 . _ - and give ids of at most ${MAX_ID_LENGTH} characters`);
  }
  return {
    out: values.out,
    count,
    seed: integer('seed', values.seed, 0, Number.MAX_SAFE_INTEGER),
    format: values.format,
    idPrefix,
    maxTurns: values['max-turns'] === undefined ? undefined : integer('max-turns', values['max-turns'], 1, MAX_TURNS),
    coverage: values.coverage,
  };
}

function battleId(prefix: string, number: number): string {
  return `${prefix}-${String(number).padStart(4, '0')}`;
}

function statTable(value: number): StatTable {
  return { hp: value, atk: value, def: value, spa: value, spd: value, spe: value };
}

function buildPool(formatId: string): Pool {
  const { Dex, TeamValidator, toID } = showdown();
  const format = Dex.formats.get(formatId);
  if (!format.exists || format.effectType !== 'Format') throw new InputError(`generate: unknown format ${JSON.stringify(formatId)}`);
  if (format.team) throw new InputError(`generate: ${format.id} does not take teams from the players`);

  const dex = Dex.forFormat(format);
  const rules = Dex.formats.getRuleTable(format);
  const validator = TeamValidator.get(format);
  const pool: Pool = {
    format: format.id,
    validator,
    teamSize: rules.maxTeamSize,
    level: rules.adjustLevel ?? rules.defaultLevel,
    statLimit: dex.currentMod.startsWith('champions') ? 32 : 252,
    statTotal: rules.evLimit ?? Infinity,
    natures: dex.natures.all().map((nature: any) => nature.name),
    elements: [],
    coverable: [],
    themes: [],
  };

  const probe = { name: 'Probe', species: '', moves: [] };
  const catalog = (kind: Kind, entries: any[], check: (entry: any) => string | null): Map<string, Element> => {
    const legal = entries.filter((entry) => check(entry) === null);
    const elements = legal.map((entry): Element => ({
      kind,
      id: entry.id,
      name: entry.name,
      damaging: kind === 'moves' && entry.category !== 'Status',
      uses: 0,
      carriers: [],
    }));
    pool.elements.push(...elements);
    return new Map(elements.map((element) => [element.id, element]));
  };
  const moves = catalog('moves', dex.moves.all(), (move) => validator.checkMove(probe, move, {}));
  const items = catalog('items', dex.items.all(), (item) => validator.checkItem(probe, item, {}));
  const megaFormes = [...items.keys()].flatMap((id) => Object.values<string>(dex.items.get(id).megaStone ?? {}));
  const megaAbilities = new Set(megaFormes.map((mega) => toID(dex.species.get(mega).abilities[0])));
  const abilities = catalog('abilities', dex.abilities.all(), (ability) =>
    megaAbilities.has(ability.id) ? null : validator.checkAbility(probe, ability, {}),
  );
  const known = (table: Map<string, Element>, names: Iterable<string>): Element[] =>
    [...new Set([...names].map((name) => table.get(toID(name))))].filter((element) => element !== undefined);

  const commonItems = [...items.values()].filter((item) => !dex.items.get(item.id).itemUser);
  for (const entry of dex.species.all()) {
    if (entry.battleOnly || validator.checkSpecies(probe, entry, entry, {}) !== null) continue;
    const species: Species = {
      name: entry.name,
      base: entry.baseSpecies,
      genders: entry.gender ? [entry.gender] : ['M', 'F'],
      abilities: [],
      items: [],
      moves: [],
      megaAbilities: new Map(),
    };
    const accepts = (tested: Element, ability: Element, item: Element, move: Element): boolean => {
      const problems = validator.validateSet(newSet(pool, species, ability, item, [move]), {});
      if (problems) tested.rejection ??= `${species.name}: ${problems[0]}`;
      return problems === null;
    };

    const ownItems = known(items, entry.requiredItems ?? [...items.keys()].filter((id) => dex.items.get(id).itemUser?.includes(entry.name)));
    const sharedItems = entry.requiredItems ? [] : commonItems;
    const [item] = [...sharedItems, ...ownItems];
    if (!item) continue;
    const learnable = known(moves, dex.species.getMovePool(entry.id));
    for (const ability of known(abilities, Object.values(entry.abilities))) {
      if (species.moves.length === 0) species.moves = learnable.filter((move) => accepts(move, ability, item, move));
      if (species.moves.some((move) => accepts(ability, ability, item, move))) species.abilities.push(ability);
    }
    const [ability] = species.abilities;
    if (!ability) continue;
    const legalOwnItems = ownItems.filter((own) => accepts(own, ability, own, species.moves[0]));
    species.items = [...sharedItems, ...legalOwnItems];

    for (const element of [...species.moves, ...species.abilities, ...species.items]) {
      element.carriers.push({ species, element });
    }
    for (const stone of legalOwnItems) {
      const mega = dex.items.get(stone.id).megaStone?.[entry.name];
      const [megaAbility] = mega ? known(abilities, [dex.species.get(mega).abilities[0]]) : [];
      if (!megaAbility) continue;
      species.megaAbilities.set(stone, megaAbility);
      megaAbility.carriers.push({ species, element: stone });
    }
  }

  const text = dex.loadTextData();
  const tables = { moves: text.Moves, items: text.Items, abilities: text.Abilities };
  pool.coverable = pool.elements.filter((element) => element.carriers.length > 0);
  for (const setter of pool.coverable) {
    const move = dex.moves.get(setter.id);
    if (setter.kind !== 'moves' || !(move.weather || move.terrain || move.pseudoWeather || move.sideCondition)) continue;
    const mention = new RegExp(`\\b(${text.Default[setter.id]?.weatherName ?? setter.name}|${setter.name})\\b`);
    const partners = pool.coverable.filter((element) => element !== setter && mention.test(tables[element.kind][element.id]?.desc ?? ''));
    if (partners.length > 0) pool.themes.push({ setter, partners, uses: 0 });
  }
  return pool;
}

function newSet(pool: Pool, species: Species, ability: Element, item: Element, moves: Element[]): PokemonSet {
  return {
    name: species.name,
    species: species.name,
    ability: ability.name,
    item: item.name,
    moves: moves.map((move) => move.name),
    nature: pool.natures[0],
    evs: { ...statTable(0), hp: 1 },
    ivs: statTable(31),
    level: pool.level,
    gender: species.genders[0],
  };
}

function leastUsed(prng: Prng, elements: Element[]): Element {
  const start = prng.random(elements.length);
  let best = elements[start];
  for (let offset = 1; offset < elements.length; offset++) {
    const element = elements[(start + offset) % elements.length];
    if (element.uses < best.uses) best = element;
  }
  return best;
}

function draftSet(pool: Pool, prng: Prng, { species, element }: Fixed, usedItems: Set<Element>, preferred: Element[]): Member {
  const pick = (elements: Element[]) => {
    const themed = preferred.length > 0 ? elements.filter((candidate) => preferred.includes(candidate)) : [];
    return leastUsed(prng, themed.length > 0 ? themed : elements);
  };
  const ability = element.kind === 'abilities' ? element : pick(species.abilities);
  const item = element.kind === 'items' ? element : pick(species.items.filter((candidate) => !usedItems.has(candidate)));
  const moves: Element[] = element.kind === 'moves' ? [element] : [];
  while (moves.length < Math.min(MAX_MOVES, species.moves.length)) {
    let options = species.moves.filter((move) => !moves.includes(move));
    if (moves.length === MAX_MOVES - 1 && !moves.some((move) => move.damaging) && options.some((move) => move.damaging)) {
      options = options.filter((move) => move.damaging);
    }
    moves.push(pick(options));
  }

  const set = newSet(pool, species, ability, item, moves);
  set.nature = prng.sample(pool.natures);
  set.gender = prng.sample(species.genders);
  const stats = Object.keys(set.evs) as (keyof StatTable)[];
  prng.shuffle(stats);
  let remaining = pool.statTotal;
  for (const stat of stats) {
    set.evs[stat] = Math.min(pool.statLimit, remaining);
    remaining -= set.evs[stat];
  }
  const megaAbility = species.megaAbilities.get(item);
  return { species, set, item, elements: [...moves, ability, item, ...(megaAbility ? [megaAbility] : [])] };
}

function addMember(pool: Pool, prng: Prng, team: Member[], targets: Element[], preferred: Element[]): boolean {
  const novelty = (member: Member) => member.elements.reduce((sum, element) => sum + 1 / (1 + element.uses) ** 2, 0);
  const usedItems = new Set(team.map((member) => member.item));
  const fits = ({ species, element }: Fixed) =>
    !team.some((member) => member.species.base === species.base) &&
    !usedItems.has(element) &&
    species.items.some((item) => !usedItems.has(item));
  let remaining = targets;
  while (remaining.length > 0) {
    const target = leastUsed(prng, remaining);
    remaining = remaining.filter((element) => element !== target);
    const carriers = target.carriers.filter(fits);
    prng.shuffle(carriers);
    const drafts = carriers.slice(0, DRAFTS_PER_SET).map((fixed) => draftSet(pool, prng, fixed, usedItems, preferred));
    drafts.sort((one, other) => novelty(other) - novelty(one));
    for (const draft of drafts) {
      if (pool.validator.validateSet(draft.set, {})) continue;
      for (const element of draft.elements) element.uses++;
      team.push(draft);
      return true;
    }
  }
  return false;
}

function draftTeam(pool: Pool, prng: Prng): Member[] {
  const team: Member[] = [];
  if (pool.themes.length > 0) {
    const fewest = Math.min(...pool.themes.map((theme) => theme.uses));
    const theme = prng.sample(pool.themes.filter(({ uses }) => uses === fewest));
    theme.uses++;
    const preferred = [theme.setter, ...theme.partners];
    addMember(pool, prng, team, [theme.setter], preferred);
    addMember(pool, prng, team, theme.partners, preferred);
  }
  while (team.length < pool.teamSize && addMember(pool, prng, team, pool.coverable, []));
  return team;
}

function plainSet({ name, species, ability, item, moves, nature, evs, ivs, level, gender }: PokemonSet): PokemonSet {
  return { name, species, ability, item, moves, nature, evs, ivs, level, gender };
}

function legalTeam(pool: Pool, prng: Prng): PokemonSet[] {
  let problems: string[] | null = null;
  for (let attempt = 0; attempt < TEAM_ATTEMPTS; attempt++) {
    const members = draftTeam(pool, prng);
    const team = members.map((member) => plainSet(member.set));
    problems = pool.validator.validateTeam(structuredClone(team));
    if (!problems) return team;
    for (const element of members.flatMap((member) => member.elements)) element.uses--;
  }
  throw new InputError(`generate: no legal team found for ${pool.format}: ${problems?.[0]}`);
}

function gapReason(element: Element): string {
  if (element.carriers.length > 0) return 'not reached with this count';
  return element.rejection ? `rejected by the validator: ${element.rejection}` : 'no legal species';
}

function coverageReport(pool: Pool, seed: number, count: number, completeAfterBattle: number | null): string {
  const kinds: Kind[] = ['moves', 'items', 'abilities'];
  const presentInTeam = Object.fromEntries(
    kinds.map((kind) => {
      const legal = pool.elements.filter((element) => element.kind === kind);
      const present = legal.filter((element) => element.uses > 0);
      return [kind, { legal: legal.length, present: present.length, fewestUses: Math.min(...present.map(({ uses }) => uses)) }];
    }),
  );
  const uncovered = pool.elements
    .filter((element) => element.uses === 0)
    .map((element) => ({ kind: element.kind, id: element.id, reason: gapReason(element) }));
  const usedInBattle = 'unknown: the generator does not play the battles';
  return `${JSON.stringify({ format: pool.format, seed, battles: count, completeAfterBattle, presentInTeam, usedInBattle, uncovered }, null, 2)}\n`;
}

function openOutput(name: string, path: string): number {
  try {
    return openSync(path, 'w');
  } catch (error) {
    throw new InputError(`generate: --${name}: ${(error as NodeJS.ErrnoException).code} when opening ${path}`);
  }
}

export async function generate(argv: string[]): Promise<number> {
  const options = parseOptions(argv);
  const pool = buildPool(options.format);
  const words = [48, 32, 16, 0].map((shift) => Math.floor(options.seed / 2 ** shift) % 65536);
  const prng: Prng = new (showdown().PRNG)(words.join(','));
  let completeAfterBattle: number | null = null;

  const file = openOutput('out', options.out);
  const coverageFile = options.coverage === undefined ? undefined : openOutput('coverage', options.coverage);
  try {
    writeSync(file, '{"schemaVersion":1,"battles":[');
    for (let number = 1; number <= options.count; number++) {
      const battle: BattleInput = {
        id: battleId(options.idPrefix, number),
        format: pool.format,
        seed: words.map(() => prng.random(65536)).join(','),
        maxTurns: options.maxTurns,
        teams: [legalTeam(pool, prng), legalTeam(pool, prng)],
      };
      writeSync(file, `${number === 1 ? '' : ','}\n${JSON.stringify(battle)}`);
      if (completeAfterBattle === null && pool.coverable.every((element) => element.uses > 0)) completeAfterBattle = number;
    }
    writeSync(file, '\n]}\n');
    if (coverageFile !== undefined) writeSync(coverageFile, coverageReport(pool, options.seed, options.count, completeAfterBattle));
  } finally {
    closeSync(file);
    if (coverageFile !== undefined) closeSync(coverageFile);
  }

  const present = pool.coverable.filter((element) => element.uses > 0).length;
  console.error(`generate: ${options.count} battles, ${present} of ${pool.coverable.length} coverable moves, items and abilities present`);
  return 0;
}
