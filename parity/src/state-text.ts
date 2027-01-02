import { isTargeted, SIDE_CONDITIONS } from './convert.ts';

export type FieldValue = string | number | boolean;
export type Fields = FieldValue[];

const BOOSTS = ['atk', 'def', 'spa', 'spd', 'spe', 'accuracy', 'evasion'];
const DURATIONS = ['confusion', 'encore', 'lockedmove', 'slowstart', 'taunt', 'yawn'];
const TIMERS = ['disable', 'throatchop', 'healblock', 'magnetrise', 'embargo', 'partiallytrapped', 'trapper'];
const HISTORY_MOVES = /(^|[~=,])(ENCORE|FAKEOUT|FIRSTIMPRESSION|BLOODMOON|GIGATONHAMMER|DISABLE|INSTRUCT|MATBLOCK|ALLYSWITCH|OBSTRUCT);/;
const TARGET_HISTORY_MOVES = /(^|[~=,])INSTRUCT;/;
const EMPTY_EFFECTS = '0,0,0,0,0,0,0,0,0,0,0,0,0:0,0,0,0,0:0,0,0,0,0';
const TEAM = [0, 1, 2, 3, 4, 5];
const MOVES = [0, 1, 2, 3];

interface FieldName {
  name: string;
  owner: string;
}

const names: FieldName[] = [];
const activeFields: Record<string, number> = {};

interface Writer {
  values: Fields;
  add(owner: string, name: string, value: FieldValue): void;
}

function createWriter(): Writer {
  const values: Fields = [];
  return {
    values,
    add(owner, name, value) {
      if (names.length === values.length) names.push({ owner, name });
      values.push(value);
    },
  };
}

const statsText = (f: string[]) => f.slice(13, 18).join('/');

function restoredText(f: string[]): string {
  const moves = f.slice(22, 26).map((move) => move.replace(/^NONE;true;/, 'NONE;false;'));
  return [f[0], f[2], f[3], f[8], statsText(f), Number(f[21]), ...moves].join();
}

function addPokemon(writer: Writer, key: string, text: string, rampaging: boolean): boolean {
  const [main, original] = text.split(',t:');
  const f = main.split(',');
  const alive = Number(f[6]) > 0;
  const add = (name: string, value: FieldValue) => writer.add(key, name, value);
  const whenAlive = (value: FieldValue) => (alive ? value : '');
  add('hp', Number(f[6]));
  add('maxhp', Number(f[7]));
  add('species', whenAlive(f[0]));
  add('types', whenAlive(`${f[2]}/${f[3]}`));
  add('baseTypes', whenAlive(`${f[4]}/${f[5]}`));
  add('ability', whenAlive(f[8]));
  add('baseAbility', f[9]);
  add('item', f[10]);
  add('stats', whenAlive(statsText(f)));
  add('status', alive ? f[18] : 'NONE');
  add('restTurns', alive && f[18] === 'SLEEP' ? Number(f[19]) : 0);
  add('sleepTurns', alive && f[18] === 'SLEEP' ? Number(f[20]) : 0);
  add('weight', whenAlive(Number(f[21])));
  add('mega', f[26]);
  for (const index of MOVES) {
    const [id, disabled, pp] = f[22 + index].split(';');
    add('move', whenAlive(id));
    add('pp', alive ? Number(pp) : 0);
    add('moveLock', alive && !rampaging ? disabled : 'false');
  }
  add('transformed', alive && !!original);
  add('original', alive && original ? restoredText(original.split('~')) : '');
  return alive;
}

interface SlotContext {
  key: string;
  alive: boolean;
  text: string[];
  guard: string;
  toxic: string;
  savedTarget: string;
  effects: string[];
  history: boolean;
  targetHistory: boolean;
  mayMoveAgain: boolean;
  paused: boolean;
  poisoned: boolean;
  holder: string[];
  species: string;
  dex: any;
}

function holdsOwnMegaStone({ holder, species, dex }: SlotContext): boolean {
  const item = dex.items.get(holder[10]);
  if (!item.megaStone || typeof item.onTakeItem !== 'function') return false;
  const baseSpecies = dex.species.get(species);
  return baseSpecies.exists && item.onTakeItem(item, { baseSpecies }) === false;
}

function addSlot(writer: Writer, context: SlotContext): void {
  const { key, alive, text, effects } = context;
  const add = (name: string, value: FieldValue, missing: FieldValue = 0) => writer.add(key, name, alive ? value : missing);
  const present = text[1].split(':');
  const ignored = new Set(['', 'NONE', 'SAVEDQUASH']);
  if (present.includes('NORETREAT')) ignored.add('TRAPPED');
  if (present.includes('TRANSFORMED')) ignored.add('TYPECHANGE');
  if (context.paused && !context.mayMoveAgain && text[16] === 'NONE') ignored.add('FLINCH');
  if (present.includes('UNBURDEN') && holdsOwnMegaStone(context)) ignored.add('UNBURDEN');
  const volatiles = present.filter((name) => !ignored.has(name)).sort();
  const has = (name: string) => volatiles.includes(name);
  const [base, timers = ''] = text[2].split(';t:');
  const durations = base.split(';');
  writer.add(key, 'active', text[0]);
  add('volatiles', volatiles.join(), '');
  DURATIONS.forEach((name, i) => add(`${name}Turns`, Number(durations[i])));
  add('allySwitchStreak', Number(durations[6] ?? 0));
  const hasMoved = text[20].startsWith('move:');
  let lastTarget = 0;
  if (context.targetHistory && alive && hasMoved) {
    const index = Number(text[20].slice('move:'.length));
    const move = context.dex.moves.get(context.holder[22 + index]?.split(';')[0]);
    if (!move.exists || isTargeted(move.target)) lastTarget = Number(durations[7] ?? 0);
  }
  add('lastTarget', lastTarget);
  const timed = timers.split(':');
  TIMERS.forEach((name, i) => add(`${name}Turns`, Number(timed[i] || 0)));
  add('substitute', has('SUBSTITUTE') ? Number(text[3]) : 0);
  BOOSTS.forEach((name, i) => add(`boost ${name}`, Number(text[4 + i])));
  writer.add(key, 'wish', text[11] === '0' ? '' : `${text[11]}/${text[12]}`);
  add('mustSwitch', text[15], 'false');
  add('savedMove', text[16], 'NONE');
  add('savedTarget', context.savedTarget, 'none');
  add('batonPass', text[17], 'false');
  add('shedTail', text[18], 'false');
  add('lastUsed', context.history && hasMoved ? text[20] : 'move:none', 'move:none');
  add('protectStreak', hasMoved || !context.paused ? Number(context.guard) : 0);
  add('toxicTurns', context.poisoned ? Number(context.toxic) : 0);
  add('leechSeeder', has('LEECHSEED') ? effects[0] : '0', '0');
  add('syrupBombTurns', has('SYRUPBOMB') ? Number(effects[1]) : 0);
  add('syrupBombSource', has('SYRUPBOMB') ? effects[2] : '0', '0');
  add('octolockSource', has('OCTOLOCK') ? effects[3] : '0', '0');
  add('boosterEnergy', effects[4], '0');
}

interface History {
  mayMoveAgain: boolean;
  paused: boolean;
  history: boolean;
  targetHistory: boolean;
  dex: any;
}

function addSide(writer: Writer, n: number, text: string, { mayMoveAgain, paused, history, targetHistory, dex }: History): void {
  const f = text.split('=');
  const [conditions, effects = EMPTY_EFFECTS] = f[7].split(';d:');
  const values = conditions.split(';');
  const slotTexts = [[f[6], ...f.slice(8, 29)], f.slice(29, 51)];
  const rampaging = slotTexts.filter((slot) => slot[1].split(':').includes('LOCKEDMOVE')).map((slot) => Number(slot[0]));
  const alive = TEAM.map((index) => addPokemon(writer, `${n}:${index}`, f[index], rampaging.includes(index)));
  const [shared, ...perSlot] = effects.split(':').map((block) => block.split(','));
  const condition = (name: string) => values[SIDE_CONDITIONS.indexOf(name)];
  slotTexts.forEach((slot, index) => {
    const roster = Number(slot[0]);
    const [current, original] = f[roster].split(',t:');
    const holder = current.split(',');
    addSlot(writer, {
      key: `${n}:${index}!`,
      alive: alive[roster],
      text: slot,
      guard: index ? f[51] : condition('protect'),
      toxic: index ? f[52] : condition('toxiccount'),
      savedTarget: f[54 - index],
      effects: perSlot[index],
      history,
      targetHistory,
      mayMoveAgain,
      paused,
      poisoned: holder[18] === 'TOXIC',
      holder,
      species: original?.split('~', 1)[0] ?? holder[0],
      dex,
    });
    writer.add(`${n}:${index}!`, 'healingWish', shared[1 + index]);
    writer.add(`${n}:${index}!`, 'futureSight', `${shared[3 + 2 * index]}/${shared[4 + 2 * index]}`);
    writer.add(`${n}:${index}!`, 'lunarDance', shared[13 + index] ?? '0');
  });
  SIDE_CONDITIONS.forEach((name, index) => {
    if (name !== 'protect' && name !== 'toxiccount') writer.add(`${n}`, name, Number(values[index]));
  });
  writer.add(`${n}`, 'residualSwitch', shared[0]);
}

export function stateFields(text: string, dex: any): Fields {
  const writer = createWriter();
  const parts = text.split('/');
  const targetHistory = TARGET_HISTORY_MOVES.test(text);
  const context = {
    mayMoveAgain: targetHistory || text.includes(',DANCER,'),
    paused: parts.slice(0, 2).some((side) => [22, 44].some((index) => side.split('=')[index] === 'true')),
    history: HISTORY_MOVES.test(text),
    targetHistory,
    dex,
  };
  addSide(writer, 0, parts[0], context);
  addSide(writer, 1, parts[1], context);
  const [weather, weatherTurns] = parts[2].split(';');
  const [terrain, terrainTurns] = parts[3].split(';');
  const [room, roomTurns] = parts[4].split(';');
  writer.add('', 'weather', weather);
  writer.add('', 'weatherTurns', weather === 'NONE' ? 0 : Number(weatherTurns));
  writer.add('', 'terrain', terrain);
  writer.add('', 'terrainTurns', terrain === 'NONE' ? 0 : Number(terrainTurns));
  writer.add('', 'trickRoom', room);
  writer.add('', 'trickRoomTurns', room === 'true' ? Number(roomTurns) : 0);
  writer.add('', 'teamPreview', parts[5]);
  const { values } = writer;
  return battleOver(values) ? values.map((value, index) => (keptAtTheEnd(names[index]) ? value : '')) : values;
}

const keptAtTheEnd = ({ owner, name }: FieldName) => name === 'active' || /^\d:\d$/.test(owner);

export function battleOver(values: Fields): boolean {
  return ['0', '1'].some((side) => names.every(({ owner, name }, index) => name !== 'hp' || owner[0] !== side || values[index] === 0));
}

export function fieldName(index: number): FieldName {
  return names[index];
}

export interface PokemonFacts {
  hp: number;
  maxhp: number;
  ability: string;
  status: string;
  resting: boolean;
  volatiles: string[];
}

export function pokemonFacts(text: string): Map<string, PokemonFacts> {
  return new Map(text.split('/').slice(0, 2).flatMap((side, n) => {
    const fields = side.split('=');
    const volatiles = new Map([[fields[6], fields[8]], [fields[29], fields[30]]]);
    return TEAM.map((index): [string, PokemonFacts] => {
      const f = fields[index].split(',');
      const present = volatiles.get(String(index))?.split(':') ?? [];
      return [`${n}:${index}`, { hp: Number(f[6]), maxhp: Number(f[7]), ability: f[8], status: f[18], resting: Number(f[19]) > 0, volatiles: present }];
    });
  }));
}

export function activeOwner(values: Fields, owner: string): string {
  if (!owner.endsWith('!')) return owner;
  activeFields[owner] ??= names.findIndex((field) => field.owner === owner && field.name === 'active');
  return `${owner[0]}:${values[activeFields[owner]]}`;
}
