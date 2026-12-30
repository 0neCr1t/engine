const LOWEST_ROLL = 85;
const HIGHEST_ROLL = 100;
const ROLLS = HIGHEST_ROLL - LOWEST_ROLL + 1;

type Method = (...args: any[]) => any;

export interface RolledDamage {
  highest: number;
  mean: number;
}

export function splitRolls(highest: number, hp: number): { surviving: number; chance: number } {
  let [fainting, lower, sum] = [0, 0, 0];
  let rolled = Math.fround(highest * Math.fround(LOWEST_ROLL / 100));
  const step = Math.fround(highest * Math.fround(0.01));
  for (let roll = LOWEST_ROLL; roll <= HIGHEST_ROLL; roll++) {
    if (Math.trunc((highest * roll) / 100) >= hp) fainting++;
    if (rolled < hp) {
      sum += Math.trunc(rolled);
      lower++;
    }
    rolled = Math.fround(rolled + step);
  }
  return fainting < ROLLS ? { surviving: Math.trunc(sum / lower), chance: fainting / ROLLS } : { surviving: 0, chance: 0 };
}

export function rollDamage(battle: any, compute: () => number): RolledDamage {
  const { randomizer, runEvent, modify, add } = battle;
  const events: { result: any; modifier: any }[] = [];
  let depth = 0;
  let last: any = null;
  let next = 0;
  let roll = HIGHEST_ROLL;
  const record: Method = (...args) => {
    const outermost = depth++ === 0;
    const result = runEvent.apply(battle, args);
    depth--;
    if (outermost) events.push({ result, modifier: args[0] === 'ModifyDamage' ? last : null });
    return result;
  };
  const replay: Method = (...args) => {
    const { result, modifier } = events[next++];
    return modifier === null ? result : modify.call(battle, args[4], modifier);
  };
  Object.assign(battle, {
    runEvent: record,
    randomizer: (damage: number) => battle.trunc(battle.trunc(damage * roll) / HIGHEST_ROLL),
    modify: (value: number, numerator: any, denominator?: number) => {
      last = numerator;
      return modify.call(battle, value, numerator, denominator);
    },
  });
  try {
    const highest = compute();
    Object.assign(battle, { runEvent: replay, add: () => {} });
    let sum = highest;
    for (roll = LOWEST_ROLL; roll < HIGHEST_ROLL; roll++) {
      next = 0;
      sum += compute();
    }
    return { highest, mean: Math.floor(sum / ROLLS) };
  } finally {
    Object.assign(battle, { randomizer, runEvent, modify, add });
  }
}
