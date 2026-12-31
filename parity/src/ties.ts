import { TreeRandom } from './tree-random.ts';

const IDENTITY = /p([12])[ab]?: ([^|\]]*)/g;
const LOCAL_LINES = new Set([
  '-damage', '-heal', '-sethp', '-boost', '-unboost', '-setboost', '-status', '-curestatus', '-enditem', '-item',
  '-start', '-end', '-activate', '-singleturn', '-singlemove', '-fail', '-immune', '-hint', '-message', '-block',
  'cant', 'split', 'debug', '-notarget', '-miss', '-crit', '-supereffective', '-resisted', '-mustrecharge', '-prepare',
]);
const NUMERIC_EVENT = /^(Modify|BasePower|.*ModifyDamage$|Effectiveness)/;

interface Member {
  owner: string;
  inert: boolean;
  ran: boolean;
  acted: boolean;
  shared: boolean;
  touched: Set<string>;
  changed: boolean;
  result: unknown;
}

export function ownerOf(holder: any): string {
  return holder?.side && holder.name !== undefined ? `${holder.side.n + 1}:${holder.name}` : '';
}

function createMember(owner: string, inert: boolean): Member {
  return { owner, inert, ran: false, acted: false, shared: false, touched: new Set(), changed: false, result: undefined };
}

function record<T>(battle: any, random: TreeRandom, member: Member, run: () => T, input?: unknown): T {
  const lines = battle.log.length;
  const faints = battle.faintQueue.length;
  const calls = random.calls;
  const result = run();
  member.ran = true;
  for (const line of battle.log.slice(lines)) {
    const command = line.split('|', 2)[1];
    if (command === 'split' || command === 'debug') continue;
    member.acted = true;
    if (!LOCAL_LINES.has(command)) member.shared = true;
    for (const [, side, name] of line.matchAll(IDENTITY)) member.touched.add(`${side}:${name}`);
  }
  if (random.calls !== calls) member.acted = true;
  if (battle.faintQueue.length > faints) member.shared = true;
  if (result !== undefined && result !== input) {
    member.changed = true;
    member.result = result;
  }
  return result;
}

export function orderMatters(members: Member[]): boolean {
  const live = members.filter((member) => !member.inert);
  const actors = live.filter((member) => member.acted || member.changed);
  if (!actors.length || live.length < 2) return false;
  if (live.some((member) => !member.ran)) return true;
  const changes = actors.filter((member) => member.changed);
  if (changes.length > 1 && changes.some((member) => member.result !== changes[0].result)) return true;
  return actors.some(
    (actor) => actor.shared || live.some((other) => other !== actor && (!other.owner || actor.touched.has(other.owner))),
  );
}

function isInert(handler: any): boolean {
  if (handler.callback !== undefined) return !!handler.effectHolder?.fainted;
  return !handler.end || handler.state?.duration !== 1;
}

function shuffleHandlers(battle: any, random: TreeRandom, eventId: string, handlers: any[], start: number, end: number) {
  if (NUMERIC_EVENT.test(eventId)) return;
  const members: Member[] = [];
  for (let i = start; i < end; i++) {
    const handler = handlers[i];
    const member = createMember(ownerOf(handler.effectHolder), isInert(handler));
    members.push(member);
    const { callback, end: finish } = handler;
    if (typeof callback === 'function') {
      handler.callback = function (this: any, ...args: any[]) {
        return record(battle, random, member, () => callback.apply(this, args), args[0]);
      };
    } else if (callback !== undefined) {
      Object.assign(member, { ran: true, changed: true, result: callback });
    }
    if (finish) {
      handler.end = function (this: any, ...args: any[]) {
        return record(battle, random, member, () => finish.apply(this, args));
      };
    }
  }
  if (members.filter((member) => !member.inert).length < 2) return;
  random.shuffleAll(handlers, start, end, () => orderMatters(members));
}

function shuffleActions(battle: any, random: TreeRandom, actions: any[], start: number, end: number) {
  const tied = actions.slice(start, end);
  const onlyMoves = tied.every((action) => action.choice === 'move');
  const hasRound = actions.some((action) => action.move?.id === 'round');
  if (!onlyMoves || hasRound) return random.shuffleAll(actions, start, end);
  const sortedAgain = actions.slice(0, start).some(({ pokemon }) => !pokemon || (pokemon.isActive && !pokemon.fainted));
  if (sortedAgain || !battle.midTurn) return;
  const first = start + random.uniform(end - start);
  [actions[start], actions[first]] = [actions[first], actions[start]];
}

export function collapseTies(battle: any, random: TreeRandom): void {
  const events: { id: string; each: boolean; members: Map<any, Member> }[] = [];
  const { eachEvent, runEvent, fieldEvent } = battle;
  const within = (id: string, each: boolean, run: () => any) => {
    events.push({ id, each, members: new Map() });
    try {
      return run();
    } finally {
      events.pop();
    }
  };
  battle.eachEvent = function (this: any, id: string, ...rest: any[]) {
    return within(id, true, () => eachEvent.call(this, id, ...rest));
  };
  battle.fieldEvent = function (this: any, id: string, ...rest: any[]) {
    return within(id, false, () => fieldEvent.call(this, id, ...rest));
  };
  battle.runEvent = function (this: any, id: string, target: any, ...rest: any[]) {
    const outer = events.at(-1);
    const member = outer?.each && outer.id === id ? outer.members.get(target) : undefined;
    const run = () => within(id, false, () => runEvent.call(this, id, target, ...rest));
    return member && !member.ran ? record(battle, random, member, run, true) : run();
  };
  random.onShuffle = (items, start, end) => {
    const event = events.at(-1);
    const first = items[start];
    if (first.effectHolder !== undefined && event) return shuffleHandlers(battle, random, event.id, items, start, end);
    if (first.choice !== undefined) return shuffleActions(battle, random, items, start, end);
    if (event?.each && first.side) {
      const members = items.slice(start, end).map((pokemon) => {
        const member = createMember(ownerOf(pokemon), pokemon.fainted);
        event.members.set(pokemon, member);
        return member;
      });
      return random.shuffleAll(items, start, end, () => orderMatters(members));
    }
    random.shuffleAll(items, start, end);
  };
}
