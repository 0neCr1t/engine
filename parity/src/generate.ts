import { closeSync, openSync, readFileSync, writeSync } from 'node:fs';
import { parseArgs } from 'node:util';
import { parseJson, readObject } from './battles.ts';
import { choose, jointOptions, seededDecision } from './choices.ts';
import { startBattle } from './compare.ts';
import { showdown } from './showdown.ts';
import { InputError } from './types.ts';
import type { BattleInput, DecisionPair, PokemonSet, StatTable } from './types.ts';

const DEFAULT_FORMAT = 'gen9championsvgc2026regmd';
const MAX_COUNT = 1_000_000;
const MAX_TURNS = 100;
const MAX_ID_LENGTH = 64;
const MAX_MOVES = 4;
const DRAFTS_PER_SET = 12;
const TEAM_ATTEMPTS = 50;
const ISOLATED_TURNS = 1;
const KINDS = ['moves', 'items', 'abilities'] as const;

type Kind = (typeof KINDS)[number];
type Prng = { random(limit: number): number; sample<T>(items: T[]): T; shuffle<T>(items: T[]): void };

interface ElementName {
  kind: Kind;
  name: string;
}

interface Element extends ElementName {
  id: string;
  damaging: boolean;
  uses: number;
  carriers: Fixed[];
  gap?: string;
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
  isolated: Element[];
  targets: Element[];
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
  isolated: ElementName[];
}

function integer(name: string, text: string | undefined, minimum: number, maximum: number): number {
  const value = Number(text);
  if (!/^\d+$/.test(text ?? '') || value < minimum || value > maximum) {
    throw new InputError(`generate: --${name} must be an integer from ${minimum} to ${maximum}`);
  }
  return value;
}

function readIsolated(path: string): ElementName[] {
  let text;
  try {
    text = readFileSync(path, 'utf8');
  } catch (error) {
    throw new InputError(`generate: --isolate: ${(error as NodeJS.ErrnoException).code} when reading ${path}`);
  }
  const lists = readObject(parseJson(text, path), path, [], KINDS);
  return KINDS.flatMap((kind) => {
    const names = lists[kind] ?? [];
    if (!Array.isArray(names) || names.some((name) => typeof name !== 'string')) {
      throw new InputError(`${path}: ${kind}: must be a list of names`);
    }
    const repeated = names.find((name, index) => names.indexOf(name) !== index);
    if (repeated !== undefined) throw new InputError(`${path}: ${kind}: ${JSON.stringify(repeated)} is repeated`);
    return names.map((name) => ({ kind, name }));
  });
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
        isolate: { type: 'string' },
      },
    }).values;
  } catch (error) {
    throw new InputError(`generate: ${(error as Error).message}`);
  }
  if (!values.out) throw new InputError('generate: --out is required');
  const count = integer('count', values.count, 1, MAX_COUNT);
  const isolated = values.isolate === undefined ? [] : readIsolated(values.isolate);
  if (count < isolated.length) {
    throw new InputError(`generate: --count must be at least ${isolated.length}, the number of elements in --isolate`);
  }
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
    isolated,
  };
}

function battleId(prefix: string, number: number): string {
  return `${prefix}-${String(number).padStart(4, '0')}`;
}

function statTable(value: number): StatTable {
  return { hp: value, atk: value, def: value, spa: value, spd: value, spe: value };
}

function isolate(pool: Pool, names: ElementName[]): void {
  pool.isolated = names.map(({ kind, name }) => {
    const element = pool.elements.find((candidate) => candidate.kind === kind && candidate.name === name);
    if (!element) throw new InputError(`generate: --isolate: ${kind}: ${JSON.stringify(name)} is not legal in ${pool.format}`);
    return element;
  });
  const allows = (species: Species, element: Element, target?: Element) =>
    [element, species.megaAbilities.get(element)].every((brought) => !brought || brought === target || !pool.isolated.includes(brought));
  for (const species of new Set(pool.coverable.flatMap(({ carriers }) => carriers.map((carrier) => carrier.species)))) {
    for (const kind of KINDS) species[kind] = species[kind].filter((element) => allows(species, element));
  }
  for (const target of pool.coverable) {
    target.carriers = target.carriers.filter(
      ({ species, element }) =>
        allows(species, element, target) && KINDS.every((kind) => kind === element.kind || species[kind].length > 0),
    );
    if (target.carriers.length === 0) target.gap = 'only possible together with an isolated element';
  }
  const impossible = pool.isolated.find((element) => element.carriers.length === 0);
  if (impossible) {
    const { kind, name } = impossible;
    throw new InputError(`generate: --isolate: ${kind}: no legal Pokemon can have ${JSON.stringify(name)}, or only with another listed element`);
  }
  pool.targets = pool.coverable.filter((element) => element.carriers.length > 0 && !pool.isolated.includes(element));
}

function buildPool({ format: formatId, isolated }: Options): Pool {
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
    isolated: [],
    targets: [],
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
      if (problems) tested.gap ??= `rejected by the validator: ${species.name}: ${problems[0]}`;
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

  pool.coverable = pool.elements.filter((element) => element.carriers.length > 0);
  pool.targets = pool.coverable;
  if (isolated.length > 0) isolate(pool, isolated);

  const text = dex.loadTextData();
  const tables = { moves: text.Moves, items: text.Items, abilities: text.Abilities };
  for (const setter of pool.targets) {
    const move = dex.moves.get(setter.id);
    if (setter.kind !== 'moves' || !(move.weather || move.terrain || move.pseudoWeather || move.sideCondition)) continue;
    const mention = new RegExp(`\\b(${text.Default[setter.id]?.weatherName ?? setter.name}|${setter.name})\\b`);
    const partners = pool.targets.filter((element) => element !== setter && mention.test(tables[element.kind][element.id]?.desc ?? ''));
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
    (element.kind === 'items' || species.items.some((item) => !usedItems.has(item)));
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

function draftTeam(pool: Pool, prng: Prng, isolated?: Element): Member[] {
  const team: Member[] = [];
  if (isolated && !addMember(pool, prng, team, [isolated], [])) return [];
  if (pool.themes.length > 0) {
    const fewest = Math.min(...pool.themes.map((theme) => theme.uses));
    const theme = prng.sample(pool.themes.filter(({ uses }) => uses === fewest));
    theme.uses++;
    const preferred = [theme.setter, ...theme.partners];
    addMember(pool, prng, team, [theme.setter], preferred);
    addMember(pool, prng, team, theme.partners, preferred);
  }
  while (team.length < pool.teamSize && addMember(pool, prng, team, pool.targets, []));
  return team;
}

function plainSet({ name, species, ability, item, moves, nature, evs, ivs, level, gender }: PokemonSet): PokemonSet {
  return { name, species, ability, item, moves, nature, evs, ivs, level, gender };
}

function legalTeam(pool: Pool, prng: Prng, isolated?: Element): PokemonSet[] {
  let problems: string[] | null = null;
  for (let attempt = 0; attempt < TEAM_ATTEMPTS; attempt++) {
    const members = draftTeam(pool, prng, isolated);
    const team = members.map((member) => plainSet(member.set));
    problems = pool.validator.validateTeam(structuredClone(team));
    if (!problems) return team;
    for (const element of members.flatMap((member) => member.elements)) element.uses--;
  }
  throw new InputError(`generate: no legal team found for ${pool.format}: ${problems?.[0]}`);
}

function gapReason(element: Element): string {
  if (element.carriers.length > 0) return 'not reached with this count';
  return element.gap ?? 'no legal species';
}

function megaOpening(battle: BattleInput): DecisionPair[] {
  const preview: DecisionPair = ['team 1234', 'team 1234'];
  const opening = startBattle(battle);
  const problem = choose(opening, preview);
  if (problem) throw new Error(`battle "${battle.id}": ${problem}`);
  opening.commitChoices();
  const evolution = jointOptions(opening, opening.sides[0]).find(({ choice }) => /^move [^,]* mega,/.test(choice));
  if (!evolution) throw new Error(`battle "${battle.id}": ${battle.teams[0][0].name} cannot evolve`);
  return [preview, [evolution.choice, seededDecision(opening, battle.seed)[1]]];
}

function coverageReport(pool: Pool, seed: number, count: number, completeAfterBattle: number | null): string {
  const presentInTeam = Object.fromEntries(
    KINDS.map((kind) => {
      const legal = pool.elements.filter((element) => element.kind === kind);
      const present = legal.filter((element) => element.uses > 0);
      const isolated = pool.isolated.filter((element) => element.kind === kind).length;
      const fewestUses = Math.min(...present.filter((element) => pool.targets.includes(element)).map(({ uses }) => uses));
      return [kind, { legal: legal.length, present: present.length, isolated, fewestUses }];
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
  const pool = buildPool(options);
  const words = [48, 32, 16, 0].map((shift) => Math.floor(options.seed / 2 ** shift) % 65536);
  const prng: Prng = new (showdown().PRNG)(words.join(','));
  let completeAfterBattle: number | null = null;

  const file = openOutput('out', options.out);
  const coverageFile = options.coverage === undefined ? undefined : openOutput('coverage', options.coverage);
  try {
    writeSync(file, '{"schemaVersion":1,"battles":[');
    for (let number = 1; number <= options.count; number++) {
      const isolated: Element | undefined = pool.isolated[number - 1];
      const battle: BattleInput = {
        id: battleId(options.idPrefix, number),
        format: pool.format,
        seed: words.map(() => prng.random(65536)).join(','),
        maxTurns: isolated ? ISOLATED_TURNS : options.maxTurns,
        teams: [legalTeam(pool, prng, isolated), legalTeam(pool, prng)],
      };
      if (isolated?.kind === 'abilities' && battle.teams[0][0].ability !== isolated.name) {
        battle.decisions = megaOpening(battle);
        battle.maxTurns = ISOLATED_TURNS + 1;
      }
      if (isolated) for (const element of pool.targets) element.uses = 0;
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
