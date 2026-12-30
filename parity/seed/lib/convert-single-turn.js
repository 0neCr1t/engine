const STATUS = { brn: 'BURN', slp: 'SLEEP', frz: 'FREEZE', par: 'PARALYZE', psn: 'POISON', tox: 'TOXIC' };
const WEATHER = {
  sunnyday: 'SUN', raindance: 'RAIN', sandstorm: 'SAND', snowscape: 'SNOW', hail: 'HAIL', snow: 'SNOW',
  desolateland: 'HARSHSUN', primordialsea: 'HEAVYRAIN', deltastream: 'DELTASTREAM',
};
const ENGINE_VOLATILES = new Set([
  'AQUARING', 'ATTRACT', 'AUTOTOMIZE', 'BANEFULBUNKER', 'BIDE', 'BOUNCE', 'BURNINGBULWARK', 'CHARGE',
  'CONFUSION', 'CURSE', 'DEFENSECURL', 'DESTINYBOND', 'DIG', 'DISABLE', 'DIVE', 'ELECTRIFY', 'ELECTROSHOT',
  'EMBARGO', 'ENCORE', 'ENDURE', 'FLASHFIRE', 'FLINCH', 'FLY', 'FOCUSENERGY', 'FOLLOWME', 'FORESIGHT',
  'FREEZESHOCK', 'GASTROACID', 'GEOMANCY', 'GLAIVERUSH', 'GRUDGE', 'HEALBLOCK', 'HELPINGHAND', 'ICEBURN',
  'IMPRISON', 'INGRAIN', 'KINGSSHIELD', 'LASERFOCUS', 'LEECHSEED', 'LOCKEDMOVE', 'MAGICCOAT', 'MAGNETRISE',
  'MAXGUARD', 'METEORBEAM', 'MINIMIZE', 'MIRACLEEYE', 'MUSTRECHARGE', 'NIGHTMARE', 'NORETREAT', 'OCTOLOCK',
  'PARTIALLYTRAPPED', 'PHANTOMFORCE', 'POWDER', 'POWERSHIFT', 'POWERTRICK', 'PROTECT', 'RAGE', 'RAGEPOWDER',
  'RAZORWIND', 'ROOST', 'SALTCURE', 'SHADOWFORCE', 'SKULLBASH', 'SKYATTACK', 'SKYDROP', 'SILKTRAP',
  'SLOWSTART', 'SMACKDOWN', 'SNATCH', 'SOLARBEAM', 'SOLARBLADE', 'SPARKLINGARIA', 'SPIKYSHIELD', 'SPOTLIGHT',
  'STOCKPILE', 'SUBSTITUTE', 'SYRUPBOMB', 'TARSHOT', 'TAUNT', 'TELEKINESIS', 'THROATCHOP', 'TRUANT', 'TORMENT',
  'UNBURDEN', 'UPROAR', 'YAWN', 'TRAPPED', 'COMMANDING', 'COMMANDED',
]);
const SIDE_CONDITIONS = [
  'auroraveil', 'craftyshield', 'healingwish', 'lightscreen', 'luckychant', 'lunardance', 'matblock', 'mist',
  'protect', 'quickguard', 'reflect', 'safeguard', 'spikes', 'stealthrock', 'stickyweb', 'tailwind',
  'toxiccount', 'toxicspikes', 'wideguard',
];
const TARGETED = new Set(['normal', 'any', 'adjacentFoe', 'adjacentAlly', 'adjacentAllyOrSelf']);

function upper(id) {
  return id ? String(id).toUpperCase() : 'NONE';
}

function typeName(name) {
  return !name || name === '???' ? 'TYPELESS' : name.toUpperCase();
}

function rosterIndex(ctx, pokemon) {
  return ctx.roster[pokemon.side.n][pokemon.set.name];
}

function choiceLock(pokemon) {
  const lock = pokemon.volatiles.choicelock;
  const rampage = pokemon.volatiles.lockedmove;
  if (rampage && rampage.move) return rampage.move;
  if (!lock || !lock.move) return null;
  const item = pokemon.getItem();
  if (!item.isChoice && pokemon.ability !== 'gorillatactics') return null;
  return lock.move;
}

function pokemonText(pokemon) {
  const types = pokemon.types;
  const baseTypes = pokemon.baseTypes && pokemon.baseTypes.length ? pokemon.baseTypes : pokemon.species.types;
  const evs = pokemon.set.evs;
  const stats = pokemon.storedStats;
  const state = pokemon.statusState || {};
  let rest = 0;
  let slept = 0;
  if (pokemon.status === 'slp') {
    if (state.source === pokemon) rest = Math.max(0, Math.min(3, state.time));
    else slept = Math.max(0, (state.startTime || 0) - (state.time || 0));
  }
  const lock = choiceLock(pokemon);
  const moves = [];
  for (let i = 0; i < 4; i++) {
    const slot = pokemon.moveSlots[i];
    if (!slot) {
      moves.push('NONE;false;32');
      continue;
    }
    const disabled = lock ? slot.id !== lock : false;
    moves.push(`${upper(slot.id)};${disabled};${slot.pp}`);
  }
  return [
    upper(pokemon.species.id),
    pokemon.level,
    typeName(types[0]),
    typeName(types[1]),
    typeName(baseTypes[0]),
    typeName(baseTypes[1]),
    pokemon.hp,
    pokemon.maxhp,
    upper(pokemon.ability),
    upper(pokemon.baseAbility),
    upper(pokemon.item),
    upper(pokemon.set.nature || 'serious'),
    [evs.hp, evs.atk, evs.def, evs.spa, evs.spd, evs.spe].join(';'),
    stats.atk,
    stats.def,
    stats.spa,
    stats.spd,
    stats.spe,
    STATUS[pokemon.status] || 'NONE',
    rest,
    slept,
    pokemon.weighthg / 10,
    ...moves,
    !!pokemon.species.isMega,
    !!pokemon.terastallized || !!pokemon.m.harnessTera,
    typeName(pokemon.teraType || 'Normal'),
  ].join(',');
}

function targetCode(pokemon, targetLoc) {
  if (!targetLoc) return 'none';
  if (targetLoc > 0) return String(targetLoc - 1);
  return String(targetLoc);
}

function slowStartTurns(pokemon) {
  if (pokemon.volatiles.slowstart) return Math.max(1, pokemon.volatiles.slowstart.duration || 0);
  return pokemon.hasAbility('slowstart') && pokemon.abilityState.counter ? pokemon.abilityState.counter : 0;
}

function volatileNames(pokemon) {
  const names = new Set();
  for (const [id, state] of Object.entries(pokemon.volatiles)) {
    const name = id.toUpperCase();
    if (id === 'twoturnmove') {
      names.add(upper(state.move));
    } else if (id === 'perishsong') {
      names.add(`PERISH${Math.max(1, Math.min(4, state.duration))}`);
    } else if (id === 'dragoncheer') {
      names.add(state.hasDragonType ? 'DRAGONCHEER2' : 'DRAGONCHEER1');
    } else if (id === 'protosynthesis' || id === 'quarkdrive') {
      names.add(`${name}${upper(state.bestStat)}`);
    } else if (id === 'obstruct' || id === 'detect') {
      names.add('PROTECT');
    } else if (id === 'trapped' || id === 'meanlook' || id === 'block') {
      names.add('TRAPPED');
    } else if (ENGINE_VOLATILES.has(name)) {
      names.add(name);
    }
  }
  if (slowStartTurns(pokemon)) names.add('SLOWSTART');
  if (pokemon.transformed) names.add('TRANSFORMED');
  const species = pokemon.species.types.join('/');
  if (pokemon.types.join('/') !== species && !pokemon.transformed) names.add('TYPECHANGE');
  return [...names].sort();
}

function pendingAction(ctx, battle, pokemon) {
  if (ctx.forceKind !== 'pivot') return null;
  for (const action of battle.queue.list) {
    if (action.choice === 'move' && action.pokemon === pokemon) return action;
  }
  return null;
}

function slotFields(ctx, battle, side, slot) {
  const pokemon = side.active[slot] || side.pokemon[slot];
  const volatiles = pokemon.fainted ? {} : pokemon.volatiles;
  const names = pokemon.fainted ? [] : volatileNames(pokemon);
  const remaining = (id, total) => {
    const state = volatiles[id];
    if (!state || state.duration === undefined) return 0;
    return Math.max(0, Math.min(total, total - state.duration));
  };
  const elapsed = (state, start, now) => (state && state[start] !== undefined ? Math.max(0, state[start] - state[now]) : 0);
  const confusion = Math.min(5, elapsed(volatiles.confusion, 'startTime', 'time'));
  const locked = Math.min(2, elapsed(volatiles.lockedmove, 'startDuration', 'trueDuration'));
  const slowstart = slowStartTurns(pokemon);
  const yawn = volatiles.yawn ? Math.max(0, Math.min(1, 2 - volatiles.yawn.duration)) : 0;
  let durations = [confusion, remaining('encore', 3), locked, slowstart, remaining('taunt', 3), yawn].join(';');
  if (volatiles.allyswitch) {
    const streak = Math.round(Math.log(volatiles.allyswitch.counter) / Math.log(3));
    durations += `;${volatiles.allyswitch.duration === 2 ? -streak : streak}`;
  }
  if (!pokemon.fainted && pokemon.lastMove && TARGETED.has(pokemon.lastMove.target) && pokemon.lastMoveTargetLoc) {
    durations += `${volatiles.allyswitch ? '' : ';0'};${pokemon.lastMoveTargetLoc}`;
  }
  const timed = [0, 0, 0, 0, 0, 0];
  if (volatiles.disable && volatiles.disable.duration) {
    const index = pokemon.moveSlots.findIndex((move) => move.id === volatiles.disable.move);
    if (index >= 0) timed[0] = (index << 4) | Math.min(8, volatiles.disable.duration);
  }
  const timer = (id) => (volatiles[id] && volatiles[id].duration ? Math.min(8, volatiles[id].duration) : 0);
  timed[1] = timer('throatchop');
  timed[2] = timer('healblock');
  timed[3] = timer('magnetrise');
  timed[4] = timer('embargo');
  timed[5] = timer('partiallytrapped');
  let trapSource = 0;
  if (volatiles.partiallytrapped && volatiles.partiallytrapped.source) {
    const source = volatiles.partiallytrapped.source;
    trapSource = source.side.n * 6 + rosterIndex(ctx, source) + 1;
  }
  if (timed.some((value) => value !== 0) || trapSource) {
    durations += `;t:${timed.join(':')}${trapSource ? `:${trapSource}` : ''}`;
  }
  const boosts = pokemon.fainted ? { atk: 0, def: 0, spa: 0, spd: 0, spe: 0, accuracy: 0, evasion: 0 } : pokemon.boosts;
  const wish = side.slotConditions[slot].wish;
  const pending = pokemon.fainted ? null : pendingAction(ctx, battle, pokemon);
  let saved = 'NONE';
  let savedTarget = 'none';
  if (pending) {
    saved = upper(pending.move.id);
    const targetType = pending.move.id === 'curse' && !pokemon.hasType('Ghost') ? 'self' : pending.move.target;
    if (TARGETED.has(targetType)) savedTarget = targetCode(pokemon, pending.targetLoc);
  }
  const flag = pokemon.switchFlag;
  const forced = !!ctx.forceKind && !pokemon.fainted && !!flag;
  let lastUsed = 'move:none';
  if (!pokemon.fainted) {
    const lastIndex = pokemon.lastMove ? pokemon.moveSlots.findIndex((move) => move.id === pokemon.lastMove.id) : -1;
    const attempt = ctx.attempt ? ctx.attempt[`${side.n}:${rosterIndex(ctx, pokemon)}`] : undefined;
    if (lastIndex >= 0 && lastIndex < 4) lastUsed = `move:${lastIndex}`;
    else if (pokemon.activeMoveActions > 0 && attempt !== undefined) lastUsed = `move:${attempt}`;
    else if (!ctx.preview) lastUsed = `switch:${rosterIndex(ctx, pokemon)}`;
  }
  let stall = volatiles.stall ? Math.round(Math.log(volatiles.stall.counter) / Math.log(3)) : 0;
  if (ctx.forceKind === 'pivot' && volatiles.stall && volatiles.stall.duration === 2) stall = Math.max(0, stall - 1);
  const toxic = pokemon.status === 'tox' ? pokemon.statusState.stage || 0 : 0;
  const fields = [
    rosterIndex(ctx, pokemon),
    names.length ? `${names.join(':')}:` : '',
    durations,
    volatiles.substitute ? volatiles.substitute.hp : 0,
    boosts.atk,
    boosts.def,
    boosts.spa,
    boosts.spd,
    boosts.spe,
    boosts.accuracy,
    boosts.evasion,
    wish ? Math.max(1, Math.min(2, wish.duration === undefined ? (wish.startingTurn === battle.turn ? 2 : 1) : wish.duration)) : 0,
    wish ? Math.min(2047, Math.floor(wish.hp)) : 0,
    0,
    0,
    forced,
    saved,
    forced && flag === 'batonpass',
    forced && flag === 'shedtail',
    false,
    lastUsed,
    false,
  ];
  return { fields, stall, toxic, savedTarget, volatiles, pokemon };
}

function sideText(ctx, battle, side) {
  const texts = [];
  const present = new Map();
  for (const pokemon of side.pokemon) present.set(rosterIndex(ctx, pokemon), pokemon);
  for (let i = 0; i < 6; i++) {
    const pokemon = present.get(i);
    if (pokemon) {
      texts.push(pokemonText(pokemon));
    } else {
      const fields = ctx.benchText[side.n][i].split(',');
      fields[6] = '0';
      texts.push(fields.join(','));
    }
  }
  const slots = [slotFields(ctx, battle, side, 0), slotFields(ctx, battle, side, 1)];
  const conditions = side.sideConditions;
  const duration = (id) => (conditions[id] ? conditions[id].duration || 1 : 0);
  const layers = (id) => (conditions[id] ? conditions[id].layers || 1 : 0);
  const values = {
    auroraveil: duration('auroraveil'),
    craftyshield: conditions.craftyshield ? 1 : 0,
    healingwish: 0,
    lightscreen: duration('lightscreen'),
    luckychant: duration('luckychant'),
    lunardance: 0,
    matblock: conditions.matblock ? 1 : 0,
    mist: duration('mist'),
    protect: slots[0].stall,
    quickguard: conditions.quickguard ? 1 : 0,
    reflect: duration('reflect'),
    safeguard: duration('safeguard'),
    spikes: layers('spikes'),
    stealthrock: conditions.stealthrock ? 1 : 0,
    stickyweb: conditions.stickyweb ? 1 : 0,
    tailwind: duration('tailwind'),
    toxiccount: slots[0].toxic,
    toxicspikes: layers('toxicspikes'),
    wideguard: conditions.wideguard ? 1 : 0,
  };
  let conditionText = SIDE_CONDITIONS.map((id) => values[id]).join(';');
  const sideBlock = [side.n === 0 && ctx.forceKind === 'residual' ? 1 : 0];
  for (let slot = 0; slot < 2; slot++) sideBlock.push(side.slotConditions[slot].healingwish ? 1 : 0);
  for (let slot = 0; slot < 2; slot++) {
    const future = side.slotConditions[slot].futuremove;
    if (future && future.source) {
      const code = future.source.side.n * 6 + rosterIndex(ctx, future.source) + 1 + (future.move === 'doomdesire' ? 12 : 0);
      const residualDone = battle.requestState === 'switch' && !battle.queue.list.some((action) => action.choice === 'residual');
      const left = future.endingTurn === undefined ? future.duration : future.endingTurn - (battle.turn - 1) % 256 + (residualDone ? 0 : 1);
      sideBlock.push(Math.max(1, Math.min(3, left)), code);
    } else {
      sideBlock.push(0, 0);
    }
  }
  sideBlock.push(0, 0, 0, 0, 0, 0);
  const lunar = [0, 1].map((slot) => (side.slotConditions[slot].lunardance ? 1 : 0));
  if (lunar[0] || lunar[1]) sideBlock.push(...lunar);
  const slotBlocks = slots.map(({ volatiles }) => {
    const seed = volatiles.leechseed;
    let seedSource = 0;
    if (seed && seed.sourceSlot) {
      seedSource = (seed.sourceSlot[1] === '1' ? 0 : 2) + (seed.sourceSlot[2] === 'a' ? 1 : 2);
    }
    const syrup = volatiles.syrupbomb;
    const sourceCode = (state) => (state && state.source ? state.source.side.n * 6 + rosterIndex(ctx, state.source) + 1 : 0);
    const booster = (volatiles.protosynthesis && volatiles.protosynthesis.fromBooster) || (volatiles.quarkdrive && volatiles.quarkdrive.fromBooster);
    return [
      seedSource,
      syrup ? Math.max(1, Math.min(3, syrup.duration || 3)) : 0,
      sourceCode(syrup),
      sourceCode(volatiles.octolock),
      booster ? 1 : 0,
    ];
  });
  const blocks = [sideBlock, ...slotBlocks];
  if (blocks.some((block) => block.some((value) => value !== 0))) {
    conditionText += `;d:${blocks.map((block) => block.join(',')).join(':')}`;
  }
  const first = slots[0].fields;
  const second = slots[1].fields;
  return [
    ...texts,
    first[0],
    conditionText,
    ...first.slice(1),
    ...second,
    slots[1].stall,
    slots[1].toxic,
    slots[1].savedTarget,
    slots[0].savedTarget,
  ].join('=');
}

function fieldText(battle) {
  const field = battle.field;
  const weather = WEATHER[field.weather] || 'NONE';
  const weatherTurns = weather === 'NONE' ? -1 : field.weatherState.duration || -1;
  const terrain = field.terrain ? field.terrain.toUpperCase() : 'NONE';
  const terrainTurns = field.terrain ? field.terrainState.duration || 0 : 0;
  const room = field.pseudoWeather.trickroom;
  return [`${weather};${weatherTurns}`, `${terrain};${terrainTurns}`, `${!!room};${room ? room.duration : 0}`];
}

function stateText(ctx, battle) {
  return [
    sideText(ctx, battle, battle.sides[0]),
    sideText(ctx, battle, battle.sides[1]),
    ...fieldText(battle),
    !!ctx.preview,
  ].join('/');
}

module.exports = { stateText, pokemonText, rosterIndex, upper, TARGETED, targetCode, SIDE_CONDITIONS };
