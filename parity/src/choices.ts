import { createHash } from 'node:crypto';
import { engineTarget, isTargeted, targetType } from './convert.ts';
import { showdown } from './showdown.ts';
import type { Choice, DecisionPair } from './types.ts';

const LEADS = 2;
const PICKED = 4;

interface SlotOption {
  choice: string;
  action: string;
  weight: number;
  target?: any;
  mega?: boolean;
  forcedPass?: boolean;
}

export interface JointOption {
  choice: string;
  action: string;
  weight: number;
}

const PASS: SlotOption = { choice: 'pass', action: 'none', weight: 1 };

export function seedFor(...parts: (string | number)[]): string {
  const digest = createHash('sha256').update(parts.join('|')).digest();
  return [0, 2, 4, 6].map((offset) => digest.readUInt16BE(offset)).join();
}

export function choose(battle: any, decision: DecisionPair): string | null {
  for (const [n, choice] of decision.entries()) {
    const side = battle.sides[n];
    const waiting = !side.activeRequest || side.activeRequest.wait;
    if (waiting && choice === null) continue;
    if (waiting) return `player ${n + 1} has nothing to decide`;
    if (choice === null) return `player ${n + 1} must decide`;
    if (!side.choose(choice)) return `player ${n + 1}: ${side.choice.error}`;
    if (!side.isChoiceDone()) return `player ${n + 1}: incomplete choice`;
  }
  return null;
}

export function previewAction(side: any, roster: number[]): string {
  return roster.map((index) => side.pokemon[index].species.id).join();
}

function pickedRoster(side: any): number[] {
  return side.choice.actions.map((action: any) => side.pokemon.indexOf(action.pokemon));
}

const ascending = (a: number, b: number) => a - b;

function canonicalRoster(roster: number[]): number[] {
  return [...roster.slice(0, LEADS).sort(ascending), ...roster.slice(LEADS).sort(ascending)];
}

function moveAction(battle: any, action: any): string {
  const { pokemon, moveid, mega, targetLoc } = action;
  if (moveid === 'recharge') return 'none';
  if (moveid === 'struggle') return moveid;
  const targeted = isTargeted(targetType(pokemon, battle.dex.moves.get(moveid))) && targetLoc;
  return `${moveid}${mega ? '-mega' : ''}${targeted ? `,${engineTarget(targetLoc)}` : ''}`;
}

function slotAction(battle: any, action: any): string {
  if (action.choice === 'pass') return 'none';
  return action.choice === 'move' ? moveAction(battle, action) : `switch ${action.target.species.id}`;
}

export function engineAction(battle: any, side: any): string {
  const { actions } = side.choice;
  if (battle.requestState === 'teampreview') return previewAction(side, canonicalRoster(pickedRoster(side)));
  if (!actions.length) return 'none;none';
  return actions.map((action: any) => slotAction(battle, action)).join(';');
}

export function comparedChoice(battle: any, decision: DecisionPair): DecisionPair {
  if (battle.requestState !== 'teampreview') return decision;
  const team = (side: any) => `team ${canonicalRoster(pickedRoster(side)).map((index) => index + 1).join('')}`;
  return [team(battle.sides[0]), team(battle.sides[1])];
}

function switchOptions(battle: any, side: any, slot: number): SlotOption[] {
  const reviving = !!side.slotConditions[slot].revivalblessing && battle.requestState === 'switch';
  return side.pokemon
    .filter((pokemon: any) => (reviving ? pokemon.fainted : !pokemon.fainted && !pokemon.isActive))
    .map((pokemon: any) => ({
      choice: `switch ${pokemon.position + 1}`,
      action: `switch ${pokemon.species.id}`,
      weight: 0.2,
      target: pokemon,
    }));
}

function targetLocations(side: any, slot: number, type: string): number[] {
  const alive = (pokemon: any) => pokemon && !pokemon.fainted && !pokemon.volatiles.commanding;
  const ally = -(LEADS - slot);
  const own = -(slot + 1);
  const allies = alive(side.active[1 - slot]) ? [ally] : [];
  if (type === 'adjacentAlly') return [ally];
  if (type === 'adjacentAllyOrSelf') return [own, ...allies];
  const foes = side.foe.active.flatMap((foe: any, index: number) => (alive(foe) ? [index + 1] : []));
  return type === 'adjacentFoe' ? foes : [...foes, ...allies];
}

function moveOptions(battle: any, side: any, slot: number, locked: string | null): SlotOption[] {
  const pokemon = side.active[slot];
  const moves = pokemon.getMoves(locked, false);
  if (!moves.length || (locked && ['recharge', 'struggle'].includes(locked))) {
    const moveid = locked ?? 'struggle';
    const { target } = pokemon.getMoveRequestData().moves[0];
    let targetLoc = 0;
    if (isTargeted(target)) {
      const positions = [1, 2, -1, -2];
      targetLoc = positions.find((location) => battle.validTargetLoc(location, pokemon, target))!;
    }
    return [{ choice: `move 1${targetLoc ? ` ${targetLoc}` : ''}`, action: moveAction(battle, { pokemon, moveid }), weight: 1 }];
  }
  if (locked) {
    const targetLoc = pokemon.volatiles[locked]?.targetLoc || pokemon.lastMoveTargetLoc || 0;
    return [{ choice: 'move 1', action: moveAction(battle, { pokemon, moveid: locked, targetLoc }), weight: 1 }];
  }
  const options: SlotOption[] = [];
  moves.forEach((entry: any, index: number) => {
    if (entry.disabled) return;
    const { category } = battle.dex.moves.get(entry.id);
    const locations = isTargeted(entry.target) ? targetLocations(side, slot, entry.target) : [0];
    for (const mega of pokemon.canMegaEvo ? [false, true] : [false]) {
      for (const targetLoc of locations) {
        const base = category === 'Status' ? 1 : 1.5;
        const ally = targetLoc < 0 && entry.target !== 'adjacentAlly' && entry.target !== 'adjacentAllyOrSelf';
        const targeted = targetLoc ? `,${engineTarget(targetLoc)}` : '';
        options.push({
          choice: `move ${index + 1}${targetLoc ? ` ${targetLoc}` : ''}${mega ? ' mega' : ''}`,
          action: `${entry.id}${mega ? '-mega' : ''}${targeted}`,
          weight: base * (ally ? 0.1 : 1) * (mega ? 2 : 1),
          mega,
        });
      }
    }
  });
  return options;
}

function slotOptions(battle: any, side: any, slot: number): SlotOption[] {
  const pokemon = side.active[slot];
  if (battle.requestState === 'switch') {
    if (!pokemon.switchFlag) return [PASS];
    return [...switchOptions(battle, side, slot), { ...PASS, forcedPass: true }];
  }
  if (pokemon.fainted || pokemon.volatiles.commanding) return [PASS];
  const locked = pokemon.getLockedMove();
  const options = moveOptions(battle, side, slot, locked);
  return locked || pokemon.trapped ? options : [...options, ...switchOptions(battle, side, slot)];
}

export interface Blocks {
  moves: Map<string, string>;
  switches: string;
  charging: string;
}

export function blocksOf(battle: any, side: any): Blocks[] {
  return side.active.map((pokemon: any): Blocks => {
    if (!pokemon) return { moves: new Map(), switches: '', charging: '' };
    const locked = pokemon.getLockedMove();
    const sources = pokemon.moveSlots.map(({ id, pp, disabledSource }: any) =>
      [id, locked ? 'a locked move' : disabledSource || (pp <= 0 ? 'no PP' : '')] as [string, string]);
    const trap = Object.keys(pokemon.volatiles).find((id) => battle.dex.conditions.get(id).onTrapPokemon);
    const switches = locked ? 'a locked move' : trap ?? (pokemon.trapped ? 'a trapping ability' : '');
    return { moves: new Map(sources), switches, charging: pokemon.volatiles.twoturnmove?.move ?? '' };
  });
}

export function jointOptions(battle: any, side: any): JointOption[] {
  if (side.activeRequest?.wait) return [{ choice: 'pass, pass', action: 'none;none', weight: 1 }];
  const [first, second] = [slotOptions(battle, side, 0), slotOptions(battle, side, 1)];
  const { forcedPassesLeft } = side.choice;
  const options: JointOption[] = [];
  for (const a of first) {
    for (const b of second) {
      if (a.target && a.target === b.target) continue;
      if (a.mega && b.mega) continue;
      const passes = Number(!!a.forcedPass) + Number(!!b.forcedPass);
      if (battle.requestState === 'switch' && passes !== forcedPassesLeft) continue;
      options.push({ choice: `${a.choice}, ${b.choice}`, action: `${a.action};${b.action}`, weight: a.weight * b.weight });
    }
  }
  return options;
}

function pairs(items: number[]): [number, number][] {
  return items.flatMap((a, i) => items.slice(i + 1).map((b): [number, number] => [a, b]));
}

export function legalActions(battle: any, side: any): string[] {
  if (battle.requestState !== 'teampreview') return jointOptions(battle, side).map((option) => option.action);
  const roster = side.pokemon.map((_: any, index: number) => index);
  return pairs(roster).flatMap((leads) =>
    pairs(roster.filter((index: number) => !leads.includes(index))).map((reserves) => previewAction(side, [...leads, ...reserves])));
}

export function seededDecision(battle: any, seed: string): DecisionPair {
  const { PRNG } = showdown();
  const random = new PRNG(seed);
  return battle.sides.map((side: any): Choice => {
    if (battle.requestState === 'teampreview') {
      const order = side.pokemon.map((_: any, index: number) => index + 1);
      random.shuffle(order);
      return `team ${order.slice(0, PICKED).join('')}`;
    }
    if (side.activeRequest?.wait) return null;
    const options = jointOptions(battle, side);
    let roll = random.random() * options.reduce((sum, option) => sum + option.weight, 0);
    return (options.find((option) => (roll -= option.weight) < 0) ?? options.at(-1)!).choice;
  }) as DecisionPair;
}
