const LOWEST_ROLL = 85;
const HIGHEST_ROLL = 100;
const ROLLS = HIGHEST_ROLL - LOWEST_ROLL + 1;

type Method = (...args: any[]) => any;

export interface RolledDamage {
  highest: number;
  rolls(): number[];
}

export const meanRoll = (rolls: number[]): number => Math.floor(rolls.reduce((sum, damage) => sum + damage, 0) / rolls.length);

function engineSurvivors(highest: number, hp: number): number[] {
  const step = Math.fround(highest * Math.fround(0.01));
  const out: number[] = [];
  let rolled = Math.fround(highest * Math.fround(LOWEST_ROLL / HIGHEST_ROLL));
  for (let roll = 0; roll < ROLLS && rolled < hp; roll++) {
    out.push(Math.trunc(rolled));
    rolled = Math.fround(rolled + step);
  }
  return out;
}

export function splitRolls(rolls: number[], hp: number): { surviving: number; chance: number } {
  const survivors = rolls.filter((damage) => damage < hp);
  if (!survivors.length) return { surviving: 0, chance: 1 };
  const expected = engineSurvivors(Math.max(...rolls), hp);
  return { surviving: meanRoll(expected.length ? expected : survivors), chance: 1 - survivors.length / rolls.length };
}

function withMethods<T>(battle: any, methods: Record<string, Method>, run: () => T): T {
  const original = Object.fromEntries(Object.keys(methods).map((name) => [name, battle[name]]));
  Object.assign(battle, methods);
  try {
    return run();
  } finally {
    Object.assign(battle, original);
  }
}

export function rollDamage(battle: any, compute: () => number): RolledDamage {
  const { runEvent, modify } = battle;
  const events: { result: any; modifier: any }[] = [];
  let depth = 0;
  let last: any = null;
  const record: Method = (...args) => {
    const outermost = depth++ === 0;
    const result = runEvent.apply(battle, args);
    depth--;
    if (outermost) events.push({ result, modifier: args[0] === 'ModifyDamage' ? last : null });
    return result;
  };
  const track: Method = (value, numerator, denominator) => {
    last = numerator;
    return modify.call(battle, value, numerator, denominator);
  };
  const highest = withMethods(battle, { runEvent: record, modify: track }, compute);
  const computeWith = (roll: number) => {
    let next = 0;
    const replay: Method = (...args) => {
      const { result, modifier } = events[next++];
      return modifier === null ? result : modify.call(battle, args[4], modifier);
    };
    const randomizer = (damage: number) => battle.trunc(battle.trunc(damage * roll) / HIGHEST_ROLL);
    return withMethods(battle, { runEvent: replay, randomizer, add: () => {} }, compute);
  };
  return { highest, rolls: () => [highest, ...Array.from({ length: ROLLS - 1 }, (_, index) => computeWith(LOWEST_ROLL + index))] };
}
