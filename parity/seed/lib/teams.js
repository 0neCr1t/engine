const fs = require('fs');
const path = require('path');
const { Dex, TeamValidator, root } = require('./sd');

const MISSING_ITEMS = new Set([
  'leek', 'bigroot', 'bindingband', 'brightpowder', 'damprock', 'focusband', 'heatrock', 'icyrock',
  'kingsrock', 'leppaberry', 'lightclay', 'metronome', 'oranberry', 'persimberry', 'scopelens',
  'smoothrock', 'terrainextender', 'zoomlens',
]);
const COMMON_ITEMS = new Set([
  'sitrusberry', 'focussash', 'leftovers', 'lifeorb', 'choicescarf', 'choiceband', 'choicespecs',
  'assaultvest', 'rockyhelmet', 'lumberry', 'mentalherb', 'whiteherb', 'weaknesspolicy', 'expertbelt',
  'mirrorherb', 'ejectbutton', 'redcard', 'airballoon', 'flameorb', 'toxicorb', 'shellbell', 'widelens',
  'mysticwater', 'charcoal', 'chopleberry', 'occaberry', 'shucaberry', 'yacheberry', 'electricseed',
  'grassyseed', 'psychicseed', 'mistyseed', 'adrenalineorb', 'quickclaw', 'normalgem',
]);
const BANNED_MOVES = new Set([
  'transform', 'metronome', 'copycat', 'mefirst', 'mirrormove', 'assist', 'naturepower', 'sketch', 'mimic',
]);
const BANNED_SPECIES = new Set(['ditto', 'zoroark', 'zoroarkhisui', 'zorua', 'zoruahisui']);
const BANNED_ABILITIES = new Set(['imposter', 'illusion']);

const TIMED_MOVES = new Set([
  'taunt', 'encore', 'disable', 'rest', 'wish', 'futuresight', 'doomdesire', 'perishsong', 'tailwind', 'trickroom',
  'reflect', 'lightscreen', 'auroraveil', 'safeguard', 'mist', 'sunnyday', 'raindance', 'sandstorm', 'snowscape',
  'electricterrain', 'grassyterrain', 'mistyterrain', 'psychicterrain', 'fakeout', 'firstimpression', 'protect', 'detect',
  'spikyshield', 'kingsshield', 'banefulbunker', 'burningbulwark', 'silktrap', 'endure', 'wideguard', 'quickguard',
  'yawn', 'spore', 'sleeppowder', 'hypnosis', 'sing', 'lovelykiss', 'grasswhistle', 'darkvoid', 'healblock',
  'psychicnoise', 'throatchop', 'magnetrise', 'embargo', 'infestation', 'whirlpool', 'firespin', 'sandtomb', 'magmastorm',
  'wrap', 'bind', 'clamp', 'snaptrap', 'thundercage', 'leechseed', 'outrage', 'thrash', 'petaldance', 'ragingfury',
  'saltcure', 'syrupbomb', 'octolock', 'uturn', 'voltswitch', 'flipturn', 'partingshot', 'batonpass', 'shedtail',
  'teleport', 'chillyreception', 'allyswitch', 'confuseray', 'swagger', 'toxic', 'healingwish', 'lunardance', 'substitute',
  'sleeptalk', 'torment', 'courtchange', 'quash', 'afteryou', 'instruct', 'charge', 'destinybond', 'aquaring', 'ingrain',
  'curse', 'hyperbeam', 'gigaimpact', 'solarbeam', 'fly', 'dig', 'dive', 'bounce', 'phantomforce', 'meteorbeam', 'roost',
]);

function build(formatId, options = {}) {
  const format = Dex.formats.get(formatId);
  const dex = Dex.mod(format.mod);
  const validator = TeamValidator.get(formatId);
  const rtab = Dex.formats.getRuleTable(format);
  const readJson = (name) => {
    const file = path.join(root, 'data/random-battles', format.mod.startsWith('champions') ? 'champions' : format.mod, name);
    return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
  };
  const doublesSets = readJson('doubles-sets.json');
  const rentalSets = format.mod.startsWith('champions') ? readJson('rrr-sets.json') : {};
  const megaStones = {};
  const items = [];
  for (const item of dex.items.all()) {
    if (item.isNonstandard) continue;
    if (item.megaStone) {
      for (const base of Object.keys(item.megaStone)) {
        (megaStones[dex.toID ? dex.toID(base) : base.toLowerCase().replace(/[^a-z0-9]/g, '')] ||= []).push(item.id);
      }
      continue;
    }
    if (item.zMove || item.isPokeball) continue;
    if (MISSING_ITEMS.has(item.id) && !options.missingItems) continue;
    if (options.exclude && options.exclude.has(item.id)) continue;
    items.push(item.id);
  }
  const species = [];
  for (const entry of dex.species.all()) {
    if (entry.isNonstandard || entry.isMega || entry.battleOnly || BANNED_SPECIES.has(entry.id)) continue;
    if (rtab.isBannedSpecies(entry)) continue;
    if (options.exclude && options.exclude.has(entry.id)) continue;
    const learnset = new Set();
    let current = entry;
    while (current) {
      const data = dex.species.getLearnsetData(current.id);
      for (const move of Object.keys(data.learnset || {})) learnset.add(move);
      if (current.changesFrom) {
        const base = dex.species.get(current.changesFrom);
        const baseData = dex.species.getLearnsetData(base.id);
        for (const move of Object.keys(baseData.learnset || {})) learnset.add(move);
      }
      current = current.prevo ? dex.species.get(current.prevo) : null;
    }
    const moves = [...learnset].filter((id) => {
      const move = dex.moves.get(id);
      return move.exists && !move.isNonstandard && !BANNED_MOVES.has(id) && !(options.exclude && options.exclude.has(id));
    });
    if (moves.length < 4) continue;
    species.push({ entry, moves });
  }
  return { format, formatId, dex, validator, items, megaStones, species, doublesSets, rentalSets, exclude: options.exclude || new Set() };
}

function toId(text) {
  return String(text).toLowerCase().replace(/[^a-z0-9]/g, '');
}

function spread(rng) {
  const stats = ['hp', 'atk', 'def', 'spa', 'spd', 'spe'];
  const evs = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
  if (rng.chance(0.6)) {
    const order = rng.shuffle(stats);
    evs[order[0]] = 32;
    evs[order[1]] = 32;
    evs[order[2]] = 2;
    return evs;
  }
  let left = 66;
  for (const stat of rng.shuffle(stats)) {
    const value = Math.min(32, rng.int(left + 1));
    evs[stat] = value;
    left -= value;
  }
  return evs;
}

function randomSet(rng, pools, used) {
  const { dex } = pools;
  for (let attempt = 0; attempt < 200; attempt++) {
    const choice = rng.weighted(pools.species, (s) => (pools.doublesSets[s.entry.id] ? 3 : 1));
    const entry = choice.entry;
    if (used.species.has(entry.baseSpecies)) continue;
    const stones = (pools.megaStones[entry.id] || []).filter((id) => !used.items.has(id));
    let item;
    let megaId = null;
    if (stones.length && used.megas < 2 && rng.chance(0.6)) {
      item = rng.pick(stones);
      megaId = toId(dex.items.get(item).megaStone[entry.name] || '');
    } else {
      const free = pools.items.filter((id) => !used.items.has(id));
      item = rng.weighted(free, (id) => (COMMON_ITEMS.has(id) ? 6 : 1));
    }
    const roleSets = (pools.doublesSets[megaId || entry.id] || pools.doublesSets[entry.id] || {}).sets || [];
    const rental = pools.rentalSets[entry.id];
    let pool;
    const roll = rng.next();
    let abilities = Object.values(entry.abilities).filter((name) => !BANNED_ABILITIES.has(toId(name)) && !pools.exclude.has(toId(name)));
    if (roleSets.length && roll < 0.55) {
      const role = rng.pick(roleSets);
      pool = role.movepool.map(toId);
      const roleAbilities = (role.abilities || []).filter((name) => abilities.includes(name));
      if (roleAbilities.length && rng.chance(0.7)) abilities = roleAbilities;
    } else if (rental && roll < 0.8) {
      pool = [rental.flagshipMove, ...rental.otherMoves].map(toId);
    } else {
      pool = choice.moves;
    }
    pool = pool.filter((id) => choice.moves.includes(id));
    if (!abilities.length) continue;
    let moves = [];
    const timed = choice.moves.filter((id) => TIMED_MOVES.has(id));
    if (choice.moves.includes('protect') && rng.chance(0.35)) moves.push('protect');
    for (let extra = 0; extra < 3; extra++) {
      if (!timed.length || moves.length >= 3 || !rng.chance(0.7)) continue;
      const favorite = rng.pick(timed);
      if (!moves.includes(favorite)) moves.push(favorite);
    }
    for (const id of rng.shuffle(pool)) {
      if (moves.length >= 4) break;
      if (!moves.includes(id)) moves.push(id);
    }
    for (const id of rng.shuffle(choice.moves)) {
      if (moves.length >= 4) break;
      if (!moves.includes(id)) moves.push(id);
    }
    if (!moves.some((id) => dex.moves.get(id).category !== 'Status')) {
      const damaging = choice.moves.filter((id) => dex.moves.get(id).category !== 'Status');
      if (!damaging.length) continue;
      moves[moves.length - 1] = rng.pick(damaging);
    }
    if (new Set(moves).size !== 4) continue;
    const set = {
      name: entry.name,
      species: entry.name,
      ability: rng.pick(abilities),
      item: dex.items.get(item).name,
      moves: rng.shuffle(moves).map((id) => dex.moves.get(id).name),
      nature: rng.pick(['Adamant', 'Jolly', 'Modest', 'Timid', 'Bold', 'Calm', 'Careful', 'Impish', 'Brave', 'Quiet', 'Relaxed', 'Sassy', 'Hardy', 'Naive', 'Hasty']),
      evs: spread(rng),
      ivs: { hp: 31, atk: 31, def: 31, spa: 31, spd: 31, spe: 31 },
      level: 50,
      gender: entry.gender || rng.pick(['M', 'F']),
    };
    if (pools.format.mod === 'gen9') {
      set.teraType = rng.pick(dex.types.names().filter((name) => name !== 'Stellar'));
      set.evs = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
      const order = rng.shuffle(['hp', 'atk', 'def', 'spa', 'spd', 'spe']);
      set.evs[order[0]] = 252;
      set.evs[order[1]] = 252;
      set.evs[order[2]] = 4;
    }
    const problems = pools.validator.validateSet(set, {});
    if (problems) {
      used.rejected = (used.rejected || 0) + 1;
      continue;
    }
    used.species.add(entry.baseSpecies);
    used.items.add(toId(set.item));
    if (megaId) used.megas++;
    return set;
  }
  throw new Error('could not build a set');
}

function randomTeam(rng, pools) {
  for (let attempt = 0; attempt < 50; attempt++) {
    const used = { species: new Set(), items: new Set(), megas: 0 };
    const team = [];
    for (let i = 0; i < 6; i++) team.push(randomSet(rng, pools, used));
    if (!pools.validator.validateTeam(team)) return team;
  }
  throw new Error('could not build a team');
}

module.exports = { TIMED_MOVES, build, randomTeam, toId, MISSING_ITEMS };
