export interface TextContext {
  bench: [string[], string[]];
}

const STATUS: Record<string, string> = { brn: 'BURN', slp: 'SLEEP', frz: 'FREEZE', par: 'PARALYZE', psn: 'POISON', tox: 'TOXIC' };
const WEATHER: Record<string, string> = {
  sunnyday: 'SUN',
  raindance: 'RAIN',
  sandstorm: 'SAND',
  snowscape: 'SNOW',
  hail: 'HAIL',
  snow: 'SNOW',
  desolateland: 'HARSHSUN',
  primordialsea: 'HEAVYRAIN',
  deltastream: 'DELTASTREAM',
};
const VOLATILES = new Set([
  'aquaring', 'attract', 'autotomize', 'banefulbunker', 'bide', 'bounce', 'burningbulwark', 'charge', 'confusion',
  'curse', 'defensecurl', 'destinybond', 'dig', 'disable', 'dive', 'electrify', 'electroshot', 'embargo', 'encore',
  'endure', 'flashfire', 'flinch', 'fly', 'focusenergy', 'followme', 'foresight', 'freezeshock', 'gastroacid',
  'geomancy', 'glaiverush', 'grudge', 'healblock', 'helpinghand', 'iceburn', 'imprison', 'ingrain', 'kingsshield',
  'laserfocus', 'leechseed', 'lockedmove', 'magiccoat', 'magnetrise', 'maxguard', 'meteorbeam', 'minimize',
  'miracleeye', 'mustrecharge', 'nightmare', 'noretreat', 'obstruct', 'octolock', 'partiallytrapped', 'phantomforce', 'powder',
  'powershift', 'powertrick', 'protect', 'rage', 'ragepowder', 'razorwind', 'roost', 'saltcure', 'shadowforce',
  'skullbash', 'skyattack', 'skydrop', 'silktrap', 'smackdown', 'snatch', 'solarbeam', 'solarblade',
  'sparklingaria', 'spikyshield', 'spotlight', 'stockpile', 'substitute', 'tarshot', 'taunt', 'telekinesis',
  'throatchop', 'truant', 'torment', 'unburden', 'uproar', 'yawn', 'commanding', 'commanded',
]);
const RENAMED_VOLATILES: Record<string, string> = {
  detect: 'PROTECT',
  trapped: 'TRAPPED',
  meanlook: 'TRAPPED',
  block: 'TRAPPED',
};
const CONVERTED_VOLATILES = new Set([
  ...Object.keys(RENAMED_VOLATILES), 'allyswitch', 'chillyreception', 'choicelock', 'dragoncheer', 'gem', 'perishsong', 'protosynthesis', 'quarkdrive',
  'stall', 'syrupbomb', 'trapper', 'twoturnmove',
]);
const CONVERTED_SLOT_CONDITIONS = new Set(['wish', 'futuremove', 'healingwish', 'lunardance']);
export const SIDE_CONDITIONS = [
  'auroraveil', 'craftyshield', 'healingwish', 'lightscreen', 'luckychant', 'lunardance', 'matblock', 'mist',
  'protect', 'quickguard', 'reflect', 'safeguard', 'spikes', 'stealthrock', 'stickyweb', 'tailwind', 'toxiccount',
  'toxicspikes', 'wideguard',
];
const LAYERED = new Set(['spikes', 'toxicspikes']);
const TIMED = ['throatchop', 'healblock', 'magnetrise', 'embargo'];
const TARGETED = new Set(['normal', 'any', 'adjacentFoe', 'adjacentAlly', 'adjacentAllyOrSelf']);
const TEAM_SIZE = 6;
const EMPTY_POKEMON = [
  'NONE,100,NORMAL,TYPELESS,NORMAL,TYPELESS,0,100,NONE,NONE,NONE,SERIOUS,0;0;0;0;0;0,100,100,100,100,100,NONE,0,0,1',
  ...new Array(4).fill('NONE;false;32'),
  'false,false,NORMAL',
].join();
const LONGEST_TIMER = 8;
const SHORTEST_CONFUSION_LEFT = 5;
const QUASHED_ORDER = 201;

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
const upper = (id: unknown) => (id ? String(id).toUpperCase() : 'NONE');
const typeName = (name?: string) => (!name || name === '???' ? 'TYPELESS' : name.toUpperCase());
const tripled = (counter: number) => Math.round(Math.log(counter) / Math.log(3));

export function isTargeted(targetType: string): boolean {
  return TARGETED.has(targetType);
}

export function engineTarget(location: number): string {
  return String(location > 0 ? location - 1 : location);
}

export function targetType(pokemon: any, move: any): string {
  return move.id === 'curse' && !pokemon.hasType('Ghost') ? 'self' : move.target;
}

const rosterCode = (pokemon: any) => (pokemon ? pokemon.side.n * TEAM_SIZE + pokemon.m.roster + 1 : 0);

function lockedInto(pokemon: any): string | null {
  const { lockedmove, choicelock } = pokemon.volatiles;
  if (lockedmove?.move) return lockedmove.move;
  if (!choicelock?.move) return null;
  return pokemon.getItem().isChoice || pokemon.ability === 'gorillatactics' ? choicelock.move : null;
}

function moveTexts(slots: any[], lock: string | null): string[] {
  return Array.from({ length: 4 }, (_, i) => {
    const slot = slots[i];
    return slot ? `${upper(slot.id)};${lock !== null && slot.id !== lock};${slot.pp}` : 'NONE;false;32';
  });
}

function sleepCounters(pokemon: any): [number, number] {
  if (pokemon.status !== 'slp') return [0, 0];
  const { source, time, startTime } = pokemon.statusState;
  return source === pokemon ? [clamp(time, 0, 3), 0] : [0, Math.max(0, startTime - time)];
}

interface Form {
  species: any;
  types: string[];
  ability: string;
  stats: any;
  weight: number;
  moves: string[];
}

function fieldsOf(pokemon: any, form: Form): string {
  const { evs, nature } = pokemon.set;
  const { stats } = form;
  const baseTypes = pokemon.baseTypes?.length ? pokemon.baseTypes : pokemon.species.types;
  return [
    upper(form.species.id),
    pokemon.level,
    typeName(form.types[0]),
    typeName(form.types[1]),
    typeName(baseTypes[0]),
    typeName(baseTypes[1]),
    pokemon.hp,
    pokemon.maxhp,
    upper(form.ability),
    upper(pokemon.baseAbility),
    upper(pokemon.item),
    upper(nature || 'serious'),
    [evs.hp, evs.atk, evs.def, evs.spa, evs.spd, evs.spe].join(';'),
    stats.atk,
    stats.def,
    stats.spa,
    stats.spd,
    stats.spe,
    STATUS[pokemon.status] || 'NONE',
    ...sleepCounters(pokemon),
    form.weight / 10,
    ...form.moves,
    !!pokemon.baseSpecies.isMega,
    false,
    typeName(pokemon.teraType || 'Normal'),
  ].join(',');
}

export function pokemonText(pokemon: any): string {
  const text = fieldsOf(pokemon, {
    species: pokemon.species,
    types: pokemon.types,
    ability: pokemon.ability,
    stats: pokemon.storedStats,
    weight: pokemon.weighthg,
    moves: moveTexts(pokemon.moveSlots, lockedInto(pokemon)),
  });
  if (!pokemon.transformed) return text;
  const original = fieldsOf(pokemon, {
    species: pokemon.baseSpecies,
    types: pokemon.baseSpecies.types,
    ability: pokemon.baseAbility,
    stats: pokemon.baseStoredStats,
    weight: pokemon.baseSpecies.weighthg,
    moves: moveTexts(pokemon.baseMoveSlots, null),
  });
  return `${text},t:${original.replaceAll(',', '~')}`;
}

export function switchPhase(battle: any): 'pivot' | 'residual' | null {
  if (battle.requestState !== 'switch') return null;
  const pending = battle.sides.some((side: any) => side.active.some((pokemon: any) => pokemon && !pokemon.fainted && pokemon.switchFlag));
  if (!pending) return null;
  return residualIsDone(battle) ? 'residual' : 'pivot';
}

function residualIsDone(battle: any): boolean {
  return battle.requestState === 'switch' && !residualIsQueued(battle);
}

const residualIsQueued = (battle: any): boolean => battle.queue.list.some((action: any) => action.choice === 'residual');

export function unrepresented(battle: any): string[] {
  const found = new Set<string>();
  const check = (states: object, converted: (id: string) => boolean) => {
    for (const id of Object.keys(states)) if (!converted(id)) found.add(battle.dex.conditions.get(id).name);
  };
  check(battle.field.pseudoWeather, (id) => id === 'trickroom');
  for (const side of battle.sides) {
    check(side.sideConditions, (id) => SIDE_CONDITIONS.includes(id));
    for (const conditions of side.slotConditions) check(conditions, (id) => CONVERTED_SLOT_CONDITIONS.has(id));
    for (const pokemon of side.active) {
      if (!pokemon || pokemon.fainted) continue;
      check(pokemon.volatiles, (id) => VOLATILES.has(id) || CONVERTED_VOLATILES.has(id));
      if (pokemon.addedType) found.add('added type');
      const { lockedmove, twoturnmove, uproar } = pokemon.volatiles;
      const locked = lockedmove?.move ?? twoturnmove?.move ?? (uproar ? 'uproar' : null);
      if (locked && !pokemon.hasMove(locked)) found.add('lock into a move that the Pokemon does not have');
    }
  }
  return [...found].sort();
}

function slowStartTurns(pokemon: any): number {
  return pokemon.hasAbility('slowstart') ? pokemon.abilityState.counter ?? 0 : 0;
}

function volatileNames(pokemon: any, pending: any, newlySwitched: boolean): string[] {
  const names = new Set<string>();
  for (const [id, state] of Object.entries<any>(pokemon.volatiles)) {
    if (RENAMED_VOLATILES[id]) names.add(RENAMED_VOLATILES[id]);
    else if (id === 'perishsong') names.add(`PERISH${clamp(state.duration, 1, 4)}`);
    else if (id === 'dragoncheer') names.add(state.hasDragonType ? 'DRAGONCHEER2' : 'DRAGONCHEER1');
    else if (id === 'protosynthesis' || id === 'quarkdrive') names.add(`${upper(id)}${upper(state.bestStat)}`);
    else if (id === 'syrupbomb') {
      if (syrupTurns(state) > 0) names.add('SYRUPBOMB');
    } else if (VOLATILES.has(id) && !(id === 'partiallytrapped' && hasLeft(state.source))) names.add(upper(id));
  }
  if (slowStartTurns(pokemon)) names.add('SLOWSTART');
  if (pokemon.ability === 'supremeoverlord') {
    const { fallen } = pokemon.abilityState;
    if (pokemon.isActive) names.add(`FALLEN${fallen ?? 0}`);
  }
  if (pokemon.transformed) names.add('TRANSFORMED');
  else if (pokemon.types.join() !== pokemon.species.types.join()) names.add('TYPECHANGE');
  if (pending?.order === QUASHED_ORDER) names.add('SAVEDQUASH');
  if (newlySwitched) names.add('NEWLYSWITCHED');
  return [...names].sort();
}

const hasLeft = (source: any) => !source.isActive || source.hp <= 0 || !source.activeTurns;

const syrupTurns = (state: any) => (state ? clamp(state.duration - 1, 0, 3) : 0);

export function lastMoveTarget(pokemon: any): number {
  const { lastMove } = pokemon;
  if (pokemon.fainted || !lastMove) return 0;
  if (lastMove.id === 'struggle') return pokemon.m.targetBeforeStruggle ?? 0;
  const move = pokemon.battle.dex.moves.get(lastMove.id);
  return isTargeted(targetType(pokemon, move)) ? pokemon.lastMoveTargetLoc ?? 0 : 0;
}

function durationsText(pokemon: any, volatiles: any): string {
  const counted = (id: string, length: number) =>
    volatiles[id]?.duration === undefined ? 0 : clamp(length - volatiles[id].duration, 0, length);
  const elapsed = (id: string, start: string, left: string, most: number) =>
    volatiles[id] ? clamp(volatiles[id][start] - volatiles[id][left], 0, most) : 0;
  const parts: (number | string)[] = [
    elapsed('confusion', 'startTime', 'time', SHORTEST_CONFUSION_LEFT),
    counted('encore', 3),
    elapsed('lockedmove', 'startDuration', 'trueDuration', 2),
    pokemon.fainted ? 0 : slowStartTurns(pokemon),
    counted('taunt', 3),
    volatiles.yawn ? clamp(2 - volatiles.yawn.duration, 0, 1) : 0,
  ];
  const { allyswitch, disable } = volatiles;
  const partiallytrapped = volatiles.partiallytrapped && !hasLeft(volatiles.partiallytrapped.source) ? volatiles.partiallytrapped : undefined;
  const lastTarget = lastMoveTarget(pokemon);
  if (allyswitch || lastTarget) {
    const streak = allyswitch ? tripled(allyswitch.counter) : 0;
    parts.push(allyswitch?.duration === 2 ? -streak || 0 : streak);
    if (lastTarget) parts.push(lastTarget);
  }
  const disabledSlot = disable ? pokemon.moveSlots.findIndex((slot: any) => slot.id === disable.move) : -1;
  const timers = [
    disabledSlot >= 0 ? (disabledSlot << 4) | Math.min(LONGEST_TIMER, disable.duration) : 0,
    ...TIMED.map((id) => Math.min(LONGEST_TIMER, volatiles[id]?.duration ?? 0)),
    Math.min(LONGEST_TIMER, partiallytrapped?.duration ?? 0),
  ];
  const trapper = rosterCode(partiallytrapped?.source);
  if (timers.some((value) => value) || trapper) parts.push(`t:${timers.join(':')}${trapper ? `:${trapper}` : ''}`);
  return parts.join(';');
}

function lastUsed(battle: any, pokemon: any): string {
  if (pokemon.fainted || battle.requestState === 'teampreview') return 'move:none';
  const index = pokemon.lastMove ? pokemon.moveSlots.findIndex((slot: any) => slot.id === pokemon.lastMove.id) : -1;
  if (index >= 0 && index < 4) return `move:${index}`;
  if (pokemon.activeMoveActions > 0 && pokemon.m.attempt >= 0) return `move:${pokemon.m.attempt}`;
  return `switch:${pokemon.m.roster}`;
}

interface SlotText {
  fields: (string | number | boolean)[];
  stall: number;
  toxic: number;
  savedTarget: string;
  volatiles: any;
}

function slotText(battle: any, side: any, slot: number): SlotText {
  const pokemon = side.active[slot] ?? side.pokemon[slot];
  const { fainted } = pokemon;
  const volatiles = fainted ? {} : pokemon.volatiles;
  const phase = switchPhase(battle);
  const pending =
    phase === 'pivot' && !fainted
      ? battle.queue.list.find((action: any) => action.choice === 'move' && action.pokemon === pokemon)
      : undefined;
  let saved = 'NONE';
  let savedTarget = 'none';
  if (pending) {
    saved = upper(pending.move.id);
    if (isTargeted(targetType(pokemon, pending.move)) && pending.targetLoc) savedTarget = engineTarget(pending.targetLoc);
  }
  const forced = !!phase && !fainted && !!pokemon.switchFlag;
  const { stall: guard, substitute } = volatiles;
  const wish = side.slotConditions[slot].wish;
  const boosts = fainted ? {} : pokemon.boosts;
  const boost = (name: string) => boosts[name] ?? 0;
  const unfinishedTurn = phase === 'pivot' || (battle.ended && residualIsQueued(battle));
  const names = fainted ? [] : volatileNames(pokemon, pending, unfinishedTurn && !pokemon.activeTurns);
  const fields = [
    pokemon.m.roster,
    names.length ? `${names.join(':')}:` : '',
    durationsText(pokemon, volatiles),
    substitute?.hp ?? 0,
    boost('atk'),
    boost('def'),
    boost('spa'),
    boost('spd'),
    boost('spe'),
    boost('accuracy'),
    boost('evasion'),
    wish ? (wish.startingTurn === battle.getOverflowedTurnCount() && !residualIsDone(battle) ? 2 : 1) : 0,
    wish ? Math.floor(wish.hp) : 0,
    0,
    0,
    forced,
    saved,
    forced && pokemon.switchFlag === 'batonpass',
    forced && pokemon.switchFlag === 'shedtail',
    false,
    lastUsed(battle, pokemon),
    false,
  ];
  const guards = guard ? tripled(guard.counter) : 0;
  return {
    fields,
    stall: phase === 'pivot' && guard?.duration === 2 ? Math.max(0, guards - 1) : guards,
    toxic: pokemon.status === 'tox' ? pokemon.statusState.stage : 0,
    savedTarget,
    volatiles,
  };
}

function sideConditionsText(side: any, first: SlotText): string {
  const own: Record<string, number> = { protect: first.stall, toxiccount: first.toxic, healingwish: 0, lunardance: 0 };
  return SIDE_CONDITIONS.map((id) => {
    if (id in own) return own[id];
    const state = side.sideConditions[id];
    if (!state) return 0;
    return LAYERED.has(id) ? state.layers : state.duration ?? 1;
  }).join(';');
}

function futureStrike(battle: any, side: any, slot: number): [number, number] {
  const strike = side.slotConditions[slot].futuremove;
  if (!strike) return [0, 0];
  const left = strike.endingTurn - battle.getOverflowedTurnCount() + (residualIsDone(battle) ? 0 : 1);
  return [clamp(left, 1, 3), rosterCode(strike.source) + (strike.move === 'doomdesire' ? 2 * TEAM_SIZE : 0)];
}

function effectsText(battle: any, side: any, slots: SlotText[]): string {
  const waiting = (id: string) => [0, 1].map((slot) => (side.slotConditions[slot][id] ? 1 : 0));
  const lunar = waiting('lunardance');
  const shared = [
    side.n === 0 && switchPhase(battle) === 'residual' ? 1 : 0,
    ...waiting('healingwish'),
    ...futureStrike(battle, side, 0),
    ...futureStrike(battle, side, 1),
    ...new Array(TEAM_SIZE).fill(0),
    ...(lunar.some(Boolean) ? lunar : []),
  ];
  const perSlot = slots.map(({ volatiles }) => {
    const { leechseed, syrupbomb, octolock, protosynthesis, quarkdrive } = volatiles;
    const seeder = leechseed?.sourceSlot ? (leechseed.sourceSlot[1] === '1' ? 0 : 2) + (leechseed.sourceSlot[2] === 'a' ? 1 : 2) : 0;
    const syrup = syrupTurns(syrupbomb);
    return [
      seeder,
      syrup,
      syrup ? rosterCode(syrupbomb.source) : 0,
      rosterCode(octolock?.source),
      protosynthesis?.fromBooster || quarkdrive?.fromBooster ? 1 : 0,
    ];
  });
  const blocks = [shared, ...perSlot];
  return blocks.some((block) => block.some(Boolean)) ? `;d:${blocks.map((block) => block.join()).join(':')}` : '';
}

function sideText(context: TextContext, battle: any, side: any): string {
  const texts = context.bench[side.n].map((bench, roster) => {
    const pokemon = side.pokemon.find((candidate: any) => candidate.m.roster === roster);
    if (pokemon) return pokemonText(pokemon);
    const fields = bench.split(',');
    fields[0] = 'NONE';
    fields[6] = '0';
    return fields.join();
  });
  const slots = [slotText(battle, side, 0), slotText(battle, side, 1)];
  const [first, second] = slots;
  return [
    ...texts,
    ...new Array(TEAM_SIZE - texts.length).fill(EMPTY_POKEMON),
    first.fields[0],
    sideConditionsText(side, first) + effectsText(battle, side, slots),
    ...first.fields.slice(1),
    ...second.fields,
    second.stall,
    second.toxic,
    second.savedTarget,
    first.savedTarget,
  ].join('=');
}

function fieldTexts({ field }: any): string[] {
  const weather = WEATHER[field.weather];
  const room = field.pseudoWeather.trickroom;
  return [
    weather ? `${weather};${field.weatherState.duration || -1}` : 'NONE;-1',
    field.terrain ? `${upper(field.terrain)};${field.terrainState.duration ?? 0}` : 'NONE;0',
    `${!!room};${room?.duration ?? 0}`,
  ];
}

export function stateText(context: TextContext, battle: any): string {
  return [
    sideText(context, battle, battle.sides[0]),
    sideText(context, battle, battle.sides[1]),
    ...fieldTexts(battle),
    battle.requestState === 'teampreview',
  ].join('/');
}
