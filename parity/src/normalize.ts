import { lastMoveTarget } from './convert.ts';
import { meanRoll, rollDamage, splitRolls } from './damage.ts';
import { collapseTies } from './ties.ts';
import { TreeRandom } from './tree-random.ts';

const AVERAGE_ROLL = 0.925;
const SPREAD_TARGETS = new Set(['allAdjacent', 'allAdjacentFoes', 'foeSide']);
const RESAMPLED_TARGETS = new Set(['randomNormal', 'scripted']);
const SELF_ROLLED: Record<string, number[]> = { effectspore: [11, 21, 30] };
const SLEEP_TURNS = [2, 3, 3];
const RAMPAGE_TURNS = [2, 3];
const LONGEST_CONFUSION = 5;

const patched = new WeakSet<object>();
const treeOf = (battle: any): TreeRandom | null => (battle.prng instanceof TreeRandom ? battle.prng : null);

function endsNow(random: TreeRandom, values: number[], elapsed: number, step: number): boolean {
  const left = values.filter((value) => value > elapsed);
  const ending = left.filter((value) => value <= elapsed + step).length;
  return ending > 0 && random.randomChance(ending, left.length);
}

function confusionTurns(shortest: number): number[] {
  return Array.from({ length: LONGEST_CONFUSION - shortest + 1 }, (_, i) => shortest + i);
}

function resolveRampage(random: TreeRandom, state: any): void {
  if (state.resolved) return;
  const elapsed = state.startDuration - state.trueDuration;
  const turns = endsNow(random, RAMPAGE_TURNS, elapsed, RAMPAGE_TURNS[0] - elapsed) ? RAMPAGE_TURNS[0] : RAMPAGE_TURNS[1];
  Object.assign(state, { startDuration: turns, trueDuration: turns - elapsed, resolved: true });
}

export function patchConditions(dex: any): void {
  if (patched.has(dex)) return;
  patched.add(dex);
  const conditions = dex.data.Conditions;
  const wrap = (id: string, name: string, around: (original: any, self: any, args: any[]) => any) => {
    const original = conditions[id][name];
    conditions[id] = {
      ...conditions[id],
      [name](this: any, ...args: any[]) {
        return around((...rest: any[]) => original.apply(this, rest), this, args);
      },
    };
    dex.conditions.conditionCache.delete(id);
  };
  const startWith = (longest: number) => (original: any, self: any, args: any[]) => {
    const random = treeOf(self);
    if (random) random.fixed = longest;
    return original(...args);
  };
  wrap('slp', 'onStart', startWith(3));
  wrap('slp', 'onBeforeMove', (original, self, args) => {
    const random = treeOf(self);
    const [pokemon] = args;
    const state = pokemon.statusState;
    if (random && state.source !== pokemon) {
      const elapsed = state.startTime - state.time;
      const step = pokemon.hasAbility('earlybird') ? 2 : 1;
      const last = Math.max(...SLEEP_TURNS);
      const turns = endsNow(random, SLEEP_TURNS, elapsed, step) ? Math.min(last, elapsed + step) : last;
      Object.assign(state, { startTime: turns, time: turns - elapsed });
    }
    return original(...args);
  });
  wrap('confusion', 'onStart', (original, self, args) => {
    const result = startWith(LONGEST_CONFUSION)(original, self, args);
    self.effectState.startTime = self.effectState.time;
    self.effectState.shortest = args[2]?.id === 'axekick' ? 3 : 2;
    return result;
  });
  wrap('confusion', 'onBeforeMove', (original, self, args) => {
    const random = treeOf(self);
    const state = args[0].volatiles.confusion;
    if (random) {
      const elapsed = state.startTime - state.time;
      const turns = endsNow(random, confusionTurns(state.shortest), elapsed, 1) ? elapsed + 1 : LONGEST_CONFUSION;
      Object.assign(state, { startTime: turns, time: turns - elapsed });
    }
    return original(...args);
  });
  wrap('lockedmove', 'onStart', (original, self, args) => {
    const result = startWith(3)(original, self, args);
    self.effectState.startDuration = self.effectState.trueDuration;
    return result;
  });
  for (const name of ['onRestart', 'onEnd']) {
    wrap('lockedmove', name, (original, self, args) => {
      const random = treeOf(self);
      if (random) resolveRampage(random, self.effectState);
      return original(...args);
    });
  }
}

export function trackAttempts(battle: any): void {
  const { runMove } = battle.actions;
  battle.actions.runMove = function (this: any, move: any, pokemon: any, targetLoc: number, options: any) {
    if (!options?.externalMove) {
      const slotOf = (id: string) => pokemon.moveSlots.findIndex((slot: any) => slot.id === id);
      const id = typeof move === 'string' ? move : move.id;
      const last = slotOf(pokemon.lastMove?.id);
      if (pokemon.activeMoveActions === 0) pokemon.m.attempt = -1;
      if (id === 'struggle') {
        pokemon.m.targetBeforeStruggle = lastMoveTarget(pokemon);
        if (last >= 0) pokemon.m.attempt = last;
      } else if (pokemon.m.attempt < 0) pokemon.m.attempt = slotOf(id);
    }
    return runMove.call(this, move, pokemon, targetLoc, options);
  };
}

export interface Modifier {
  name: string;
  value: number;
}

export interface Hit {
  move: string;
  target: string;
  critical: boolean;
  highest: number;
  confusion: boolean;
  modifiers: Modifier[];
  survival: string;
}

export interface Attempt {
  move: string;
  modifiers: Modifier[];
}

export interface Records {
  hits: Hit[];
  attempts: Attempt[];
}

function survivalEffect(target: any): string {
  if (target.volatiles.endure) return 'Endure';
  if (target.hp < target.maxhp) return '';
  if (target.hasAbility('sturdy')) return 'Sturdy';
  return target.hasItem('focussash') ? 'Focus Sash' : '';
}

function hitPointsOf(target: any, source: any, move: any): number {
  const { substitute } = target.volatiles;
  return substitute && target !== source && !move.flags.bypasssub && !move.infiltrates ? substitute.hp : target.hp;
}

export interface NormalizeOptions {
  collapse: boolean;
}

export function normalize(battle: any, random: TreeRandom, options: NormalizeOptions = { collapse: true }): Records {
  const hits: Hit[] = [];
  const attempts: Attempt[] = [];
  const { actions, queue } = battle;
  const average = (value: any) => (typeof value === 'number' && value > 0 ? Math.max(1, battle.trunc(value * AVERAGE_ROLL)) : value);
  const wrap = (owner: any, name: string, around: (original: any, args: any[]) => any) => {
    const original = owner[name];
    owner[name] = function (this: any, ...args: any[]) {
      return around((...rest: any[]) => original.apply(this, rest), args);
    };
  };
  const muted = (run: () => any) => {
    random.muted++;
    try {
      return run();
    } finally {
      random.muted--;
    }
  };
  const withThresholds = (thresholds: number[], run: () => any) => {
    random.thresholds.push(thresholds);
    try {
      return run();
    } finally {
      random.thresholds.pop();
    }
  };
  battle.prng = random;
  battle.randomizer = (damage: number) => damage;
  const modifiers = new Map<string, Modifier>();
  let firstRoll = { target: null, highest: 0, value: 0 };
  const keyOf = (pokemon: any) => `${pokemon.side.n}:${pokemon.m.roster}`;
  wrap(actions, 'modifyDamage', (original, args) => {
    const [, source, target, move] = args;
    const { highest, rolls } = rollDamage(battle, () => original(...args));
    hits.push({
      move: move.id,
      target: keyOf(target),
      critical: !!target.getMoveHitData(move).crit,
      highest,
      confusion: false,
      modifiers: [...modifiers.values()],
      survival: survivalEffect(target),
    });
    if (move.id === 'beatup' && move.hit < move.multihit) return meanRoll(rolls());
    if (hits.at(-1)!.critical) return average(highest);
    if (move.multihit && move.id !== 'beatup' && move.hit > 1 && target === firstRoll.target) {
      return highest === firstRoll.highest ? firstRoll.value : average(highest);
    }
    const hp = hitPointsOf(target, source, move);
    const { surviving, chance } = highest < hp ? { surviving: 0, chance: 0 } : splitRolls(rolls(), hp);
    const divided = chance > 0 && (chance < 1 || average(highest) < hp);
    const value = [average(highest), surviving, hp][divided ? random.branch([0, 1 - chance, chance], [1, 0, 0]) : 0];
    firstRoll = { target, highest, value };
    return value;
  });
  wrap(actions, 'getConfusionDamage', (original, args) => {
    const highest = original(...args);
    hits.push({ move: 'confusion', target: keyOf(args[0]), critical: false, highest, confusion: true, modifiers: [], survival: '' });
    return average(highest);
  });
  const recording = (run: () => any) => {
    const { chainModify } = battle;
    modifiers.clear();
    battle.chainModify = function (this: any, numerator: number | number[], denominator = 1) {
      const { name } = this.effect;
      modifiers.set(name, { name, value: Array.isArray(numerator) ? numerator[0] / numerator[1] : numerator / denominator });
      return chainModify.call(this, numerator, denominator);
    };
    try {
      return run();
    } finally {
      battle.chainModify = chainModify;
    }
  };
  wrap(battle, 'runEvent', (original, args) => {
    if (args[0] !== 'ModifyAccuracy') return original(...args);
    const accuracy = recording(() => original(...args));
    attempts.push({ move: args[3].name, modifiers: [...modifiers.values()] });
    return accuracy;
  });
  wrap(actions, 'getDamage', (original, args) => {
    const depth = battle.eventDepth;
    const { randomChance } = battle;
    battle.randomChance = function (this: any, numerator: number, denominator: number) {
      random.critical = battle.eventDepth === depth && numerator === 1;
      try {
        return randomChance.call(this, numerator, denominator);
      } finally {
        random.critical = false;
      }
    };
    try {
      return recording(() => original(...args));
    } finally {
      battle.randomChance = randomChance;
    }
  });
  wrap(actions, 'hitStepMoveHitLoop', (original, args) => {
    const [, pokemon, move] = args;
    if (Array.isArray(move.multihit)) move.multihit = pokemon.hasItem('loadeddice') ? 4 : 3;
    else if (move.multihit === 10) move.multihit = pokemon.hasItem('widelens') ? 9 : 6;
    move.multiaccuracy = false;
    return original(...args);
  });
  wrap(actions, 'secondaries', (original, args) =>
    withThresholds((args[3].secondaries ?? []).map((secondary: any) => secondary.chance ?? 100), () => original(...args)));
  wrap(actions, 'selfDrops', (original, args) => withThresholds([args[3].self?.chance ?? 100], () => original(...args)));
  wrap(battle, 'random', (original, args) =>
    battle.effect && SELF_ROLLED[battle.effect.id] ? withThresholds(SELF_ROLLED[battle.effect.id], () => original(...args)) : original(...args));
  if (!options.collapse) return { hits, attempts };
  let ordering = 0;
  const whileOrdering = (original: any, args: any[]) => {
    ordering++;
    try {
      return original(...args);
    } finally {
      ordering--;
    }
  };
  wrap(queue, 'resolveAction', whileOrdering);
  wrap(battle, 'getActionSpeed', whileOrdering);
  wrap(queue, 'insertChoice', (original, args) => (args[0].choice === 'runSwitch' ? muted(() => original(...args)) : original(...args)));
  wrap(battle, 'getRandomTarget', (original, args) => {
    const { target } = battle.dex.moves.get(args[1]);
    const irrelevant = SPREAD_TARGETS.has(target) || (ordering > 0 && RESAMPLED_TARGETS.has(target));
    return irrelevant ? muted(() => original(...args)) : original(...args);
  });
  collapseTies(battle, random);
  return { hits, attempts };
}
