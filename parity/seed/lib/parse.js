const { SIDE_CONDITIONS } = require('./convert');

const BOOSTS = ['atk', 'def', 'spa', 'spd', 'spe', 'acc', 'eva'];
const DURATIONS = ['confusion', 'encore', 'lockedmove', 'slowstart', 'taunt', 'yawn'];

function parsePokemon(text) {
  const [main, snapshot] = text.split(',t:');
  const f = main.split(',');
  return {
    id: f[0], level: f[1], types: [f[2], f[3]], baseTypes: [f[4], f[5]], hp: Number(f[6]), maxhp: Number(f[7]),
    ability: f[8], baseAbility: f[9], item: f[10], nature: f[11], evs: f[12],
    stats: f.slice(13, 18).map(Number), status: f[18], rest: Number(f[19]), slept: Number(f[20]), weight: f[21],
    moves: f.slice(22, 26).map((move) => {
      const [id, disabled, pp] = move.split(';');
      return { id, disabled: disabled === 'true', pp: Number(pp) };
    }),
    mega: f[26] === 'true', tera: f[27] === 'true', teraType: f[28], snapshot: snapshot || null,
  };
}

function parseSlot(f) {
  const [base, timed] = f[2].split(';t:');
  const parts = base.split(';');
  const durations = {};
  DURATIONS.forEach((name, i) => {
    durations[name] = Number(parts[i] || 0);
  });
  durations.allySwitch = Number(parts[6] || 0);
  durations.lastTarget = parts[7] || '0';
  durations.timed = timed || '';
  return {
    active: Number(f[0]),
    volatiles: f[1].split(':').filter((name) => name && name !== 'NONE').sort(),
    durations,
    sub: Number(f[3]),
    boosts: f.slice(4, 11).map(Number),
    wish: [Number(f[11]), Number(f[12])],
    future: [Number(f[13]), f[14]],
    force: f[15] === 'true',
    saved: f[16],
    baton: f[17] === 'true',
    shed: f[18] === 'true',
    lastUsed: f[20],
  };
}

function parseSide(text) {
  const f = text.split('=');
  const [conditionText, effects] = f[7].split(';d:');
  const values = conditionText.split(';').map(Number);
  const conditions = {};
  SIDE_CONDITIONS.forEach((name, i) => {
    conditions[name] = values[i];
  });
  const first = parseSlot([f[6], ...f.slice(8, 29)]);
  first.protect = conditions.protect;
  first.toxic = conditions.toxiccount;
  const slots = [first];
  if (f.length > 29) {
    const second = parseSlot(f.slice(29, 51));
    second.protect = Number(f[51]);
    second.toxic = Number(f[52]);
    second.savedTarget = f[53];
    first.savedTarget = f[54];
    slots.push(second);
  }
  return { pokemon: f.slice(0, 6).map(parsePokemon), conditions, effects: effects || '', slots };
}

function parseState(text) {
  const parts = text.split('/');
  const [weather, weatherTurns] = parts[2].split(';');
  const [terrain, terrainTurns] = parts[3].split(';');
  const [room, roomTurns] = parts[4].split(';');
  return {
    sides: [parseSide(parts[0]), parseSide(parts[1])],
    weather, weatherTurns: Number(weatherTurns), terrain, terrainTurns: Number(terrainTurns),
    room: room === 'true', roomTurns: Number(roomTurns), preview: parts[5] === 'true',
  };
}

const HISTORY_MOVES = new Set(['ENCORE', 'FAKEOUT', 'FIRSTIMPRESSION', 'BLOODMOON', 'GIGATONHAMMER', 'DISABLE', 'INSTRUCT', 'MATBLOCK', 'ALLYSWITCH', 'OBSTRUCT']);

function flatten(state) {
  const tracked = state.sides.some((side) => side.pokemon.some((p) => p.moves.some((move) => HISTORY_MOVES.has(move.id))));
  const strict = {};
  const soft = {};
  const hp = {};
  state.sides.forEach((side, n) => {
    side.pokemon.forEach((p, i) => {
      const key = `s${n}.m${i}`;
      hp[`${key}.hp`] = { value: p.hp, mon: `${n}:${i}` };
      strict[`${key}.id`] = p.hp > 0 ? p.id : '';
      strict[`${key}.maxhp`] = p.maxhp;
      strict[`${key}.status`] = p.hp > 0 ? p.status : 'NONE';
      strict[`${key}.item`] = p.item;
      strict[`${key}.ability`] = p.hp > 0 ? p.ability : '';
      strict[`${key}.types`] = p.hp > 0 ? p.types.join('/') : '';
      strict[`${key}.stats`] = p.stats.join('/');
      strict[`${key}.mega`] = p.mega;
      strict[`${key}.tera`] = p.tera;
      p.moves.forEach((move, j) => {
        strict[`${key}.move${j}`] = move.id;
        strict[`${key}.pp${j}`] = move.pp;
        strict[`${key}.disabled${j}`] = p.hp > 0 ? move.disabled : false;
      });
      soft[`${key}.rest`] = p.hp > 0 && p.status === 'SLEEP' ? p.rest : 0;
      soft[`${key}.slept`] = p.hp > 0 && p.status === 'SLEEP' ? p.slept : 0;
      soft[`${key}.baseAbility`] = p.baseAbility;
      soft[`${key}.baseTypes`] = p.baseTypes.join('/');
    });
    side.slots.forEach((slot, s) => {
      const key = `s${n}.a${s}`;
      strict[`${key}.active`] = slot.active;
      if (slot.volatiles.includes('LOCKEDMOVE')) {
        for (let j = 0; j < 4; j++) strict[`s${n}.m${slot.active}.disabled${j}`] = false;
      }
      const alive = side.pokemon[slot.active].hp > 0;
      if (!alive) return;
      for (const name of slot.volatiles) {
        if (name === 'SAVEDQUASH') continue;
        strict[`${key}.vol.${name}`] = true;
      }
      slot.boosts.forEach((value, b) => {
        strict[`${key}.boost.${BOOSTS[b]}`] = value;
      });
      hp[`${key}.sub`] = { value: slot.volatiles.includes('SUBSTITUTE') ? slot.sub : 0, mon: `${n}:${slot.active}` };
      strict[`${key}.force`] = slot.force;
      for (const [name, value] of Object.entries(slot.durations)) if (name !== 'lastTarget') soft[`${key}.dur.${name}`] = value;
      soft[`${key}.wish`] = slot.wish[0] ? slot.wish.join('/') : '0/0';
      soft[`${key}.saved`] = `${slot.saved}/${slot.savedTarget}`;
      soft[`${key}.baton`] = slot.baton;
      soft[`${key}.shed`] = slot.shed;
      soft[`${key}.lastUsed`] = tracked && slot.lastUsed.startsWith('move:') ? slot.lastUsed : 'move:none';
      soft[`${key}.protect`] = slot.protect;
      soft[`${key}.toxic`] = side.pokemon[slot.active].status === 'TOXIC' ? slot.toxic : 0;
    });
    for (const [name, value] of Object.entries(side.conditions)) {
      if (name === 'protect' || name === 'toxiccount') continue;
      strict[`s${n}.sc.${name}`] = value;
    }
    const blocks = (side.effects || '0,0,0,0,0,0,0:0,0,0,0,0:0,0,0,0,0').split(':').map((block) => block.split(',').map(Number));
    ['residualSwitch', 'healingWish0', 'healingWish1', 'strikeTurns0', 'strikeSource0', 'strikeTurns1', 'strikeSource1'].forEach((name, i) => {
      soft[`s${n}.fx.${name}`] = blocks[0][i];
    });
    soft[`s${n}.fx.lunar`] = `${blocks[0][13] || 0}/${blocks[0][14] || 0}`;
    side.slots.forEach((slot, i) => {
      const values = blocks[i + 1] || [0, 0, 0, 0, 0];
      const alive = side.pokemon[slot.active].hp > 0;
      const has = (name) => alive && slot.volatiles.includes(name);
      soft[`s${n}.a${i}.fx.seedSource`] = has('LEECHSEED') ? values[0] : 0;
      soft[`s${n}.a${i}.fx.syrupTurns`] = has('SYRUPBOMB') ? values[1] : 0;
      soft[`s${n}.a${i}.fx.syrupSource`] = has('SYRUPBOMB') ? values[2] : 0;
      soft[`s${n}.a${i}.fx.octolockSource`] = has('OCTOLOCK') ? values[3] : 0;
      soft[`s${n}.a${i}.fx.booster`] = alive ? values[4] : 0;
    });
  });
  strict.weather = state.weather;
  strict.weatherTurns = state.weather === 'NONE' ? 0 : state.weatherTurns;
  strict.terrain = state.terrain;
  strict.terrainTurns = state.terrain === 'NONE' ? 0 : state.terrainTurns;
  strict.room = state.room;
  strict.roomTurns = state.room ? state.roomTurns : 0;
  return { strict, soft, hp };
}

module.exports = { parseState, flatten, BOOSTS };
