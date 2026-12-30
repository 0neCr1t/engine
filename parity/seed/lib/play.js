const { Battle, Dex, Teams, PRNG } = require('./sd');
const convert = require('./convert');
const rngs = require('./rng');

function patchConditions(mod) {
  const data = Dex.mod(mod).data.Conditions;
  const wrap = (id, apply) => {
    const entry = data[id];
    if (!entry || entry.patchedForHarness) return;
    const original = entry.onStart;
    entry.onStart = function (...args) {
      const result = original.apply(this, args);
      apply(this.effectState);
      return result;
    };
    entry.patchedForHarness = true;
  };
  wrap('confusion', (state) => {
    state.startTime = state.time;
  });
  wrap('lockedmove', (state) => {
    state.trueDuration = 3;
    state.startDuration = 3;
  });
}

function instrument(battle) {
  const gross = {};
  const spread = battle.spreadDamage;
  battle.spreadDamage = function (damage, targets, source, effect, instafaint) {
    const result = spread.call(this, damage, targets, source, effect, instafaint);
    const resolved = typeof effect === 'string' ? this.dex.conditions.get(effect) : effect || this.effect;
    const fromMove = resolved && resolved.effectType === 'Move';
    if (targets) {
      for (let i = 0; i < targets.length; i++) {
        const target = targets[i];
        const dealt = result[i];
        if (!target || typeof dealt !== 'number' || !dealt) continue;
        const key = `${target.side.n}:${target.set.name}`;
        const entry = (gross[key] ||= { move: 0, other: 0 });
        if (fromMove) entry.move += dealt;
        else entry.other += dealt;
      }
    }
    return result;
  };
  const terastallize = battle.actions.terastallize;
  battle.actions.terastallize = function (pokemon) {
    const result = terastallize.call(this, pokemon);
    if (pokemon.terastallized) pokemon.m.harnessTera = true;
    return result;
  };
  const trunc = battle.trunc;
  battle.randomizer = function (baseDamage) {
    this.random(16);
    return trunc(baseDamage * 0.925);
  };
  const sample = battle.sample;
  battle.sample = function (items) {
    const picked = sample.call(this, items);
    if (items.length === 20 && items[0] === 2 && items[19] === 5) return 3;
    return picked;
  };
  return gross;
}

function restore(snapshot, seed) {
  const battle = Battle.fromJSON(snapshot);
  const source = rngs.make(seed);
  battle.prng = new PRNG([0, 1, 2, 3].map(() => source.int(65536)).join(','));
  const gross = instrument(battle);
  return { battle, gross };
}

function forceKind(battle) {
  if (battle.requestState !== 'switch') return null;
  const live = battle.sides.some((side) => side.active.some((p) => p && !p.fainted && p.switchFlag));
  if (!live) return null;
  return battle.queue.list.some((action) => action.choice === 'residual') ? 'pivot' : 'residual';
}

function engineTarget(loc) {
  return loc > 0 ? String(loc - 1) : String(loc);
}

function slotOptions(battle, side, slot) {
  const pokemon = side.active[slot];
  const request = side.activeRequest || {};
  const bench = side.pokemon.filter((p) => !p.fainted && !p.isActive);
  const switches = bench.map((p) => ({ sd: `switch ${p.position + 1}`, eng: `switch ${p.species.id}`, kind: 'switch', to: p.position }));
  if (battle.requestState === 'switch') {
    const forced = request.forceSwitch && request.forceSwitch[slot];
    if (!forced) return [{ sd: 'pass', eng: 'none', kind: 'pass' }];
    return [...switches, { sd: 'pass', eng: 'none', kind: 'forcedpass' }];
  }
  if (!pokemon || pokemon.fainted || pokemon.volatiles.commanding) return [{ sd: 'pass', eng: 'none', kind: 'pass' }];
  const options = [];
  const locked = pokemon.getLockedMove();
  const moves = pokemon.getMoves(locked, false);
  const foes = side.foe.active;
  const ally = side.active[1 - slot];
  const alive = (p) => p && !p.fainted && !p.volatiles.commanding;
  moves.forEach((entry, index) => {
    if (entry.disabled) return;
    const move = battle.dex.moves.get(entry.id);
    if (entry.id === 'recharge') {
      options.push({ sd: 'move 1', eng: 'none', kind: 'move', id: entry.id });
      return;
    }
    if (entry.id === 'struggle') {
      options.push({ sd: 'move 1', eng: 'struggle', kind: 'move', id: entry.id });
      return;
    }
    const megas = [{ sd: '', eng: '' }];
    if (pokemon.canMegaEvo && !locked) megas.push({ sd: ' mega', eng: '-mega', mega: true });
    if (pokemon.canTerastallize && !locked) megas.push({ sd: ' terastallize', eng: '-tera', mega: true });
    if (locked) {
      const type = entry.id === 'curse' && !pokemon.hasType('Ghost') ? 'self' : move.target;
      let loc = pokemon.lastMoveTargetLoc || 0;
      if (pokemon.volatiles.twoturnmove && pokemon.volatiles.twoturnmove.targetLoc) loc = pokemon.volatiles.twoturnmove.targetLoc;
      const eng = convert.TARGETED.has(type) && loc ? `${entry.id},${engineTarget(loc)}` : entry.id;
      options.push({ sd: 'move 1', eng, kind: 'move', id: entry.id, locked: true });
      return;
    }
    const type = entry.target || move.target;
    const targets = [];
    if (type === 'normal' || type === 'any' || type === 'adjacentFoe') {
      foes.forEach((foe, i) => {
        if (alive(foe)) targets.push(i + 1);
      });
      if (type !== 'adjacentFoe' && alive(ally)) targets.push(-(2 - slot));
    } else if (type === 'adjacentAlly') {
      if (alive(ally)) targets.push(-(2 - slot));
    } else if (type === 'adjacentAllyOrSelf') {
      targets.push(-(slot + 1));
      if (alive(ally)) targets.push(-(2 - slot));
    }
    for (const { sd: suffix, eng: engineSuffix, mega } of megas) {
      if (convert.TARGETED.has(type)) {
        for (const loc of targets) {
          options.push({
            sd: `move ${index + 1} ${loc}${suffix}`,
            eng: `${entry.id}${engineSuffix},${engineTarget(loc)}`,
            kind: 'move', id: entry.id, loc, mega, category: move.category,
          });
        }
      } else {
        options.push({ sd: `move ${index + 1}${suffix}`, eng: `${entry.id}${engineSuffix}`, kind: 'move', id: entry.id, mega, category: move.category });
      }
    }
  });
  if (!options.length && !locked) options.push({ sd: 'move 1', eng: 'struggle', kind: 'move', id: 'struggle' });
  if (!locked && !pokemon.trapped && !pokemon.volatiles.commanded) options.push(...switches);
  return options;
}

function jointOptions(battle, side) {
  const first = slotOptions(battle, side, 0);
  const second = slotOptions(battle, side, 1);
  const bench = side.pokemon.filter((p) => !p.fainted && !p.isActive).length;
  const out = [];
  for (const a of first) {
    for (const b of second) {
      if (a.kind === 'switch' && b.kind === 'switch' && a.to === b.to) continue;
      if (a.mega && b.mega) continue;
      const passes = (a.kind === 'forcedpass' ? 1 : 0) + (b.kind === 'forcedpass' ? 1 : 0);
      const forcedSlots = [a, b].filter((o) => o.kind === 'forcedpass' || (battle.requestState === 'switch' && o.kind === 'switch')).length;
      if (passes && passes !== Math.max(0, forcedSlots - bench)) continue;
      out.push({ sd: `${a.sd}, ${b.sd}`, eng: `${a.eng};${b.eng}`, parts: [a, b] });
    }
  }
  return out;
}

function weight(option, policy) {
  let total = 1;
  for (const part of option.parts) {
    if (part.kind === 'switch') total *= policy.switchWeight;
    else if (part.kind === 'move') {
      let w = 1;
      if (part.category && part.category !== 'Status') w = part.loc !== undefined && part.loc < 0 ? 0.1 : 3;
      else if (part.category === 'Status') w = 1.5;
      if (part.mega) w *= 2;
      total *= w;
    }
  }
  return total;
}

module.exports = { patchConditions, restore, forceKind, jointOptions, weight, instrument, Battle, Dex, Teams, PRNG };
