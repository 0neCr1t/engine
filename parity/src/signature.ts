import type { Blocks } from './choices.ts';
import { type Difference, isSurvival } from './match.ts';
import type { Hit } from './normalize.ts';
import type { PokemonFacts } from './state-text.ts';

export interface SignatureContext {
  names: string[][];
  before: Map<string, PokemonFacts>;
  dex: any;
}

export interface Evidence {
  log: string[];
  hits: Hit[];
}

export interface CauseGroup {
  signature: string;
  differences: Difference[];
}

interface Segment {
  cause: string;
  move: any;
  user: string;
  lines: string[];
}

interface Mention {
  line: string;
  position: number;
}

interface Cause {
  name: string;
  position: number;
  unseen?: boolean;
}

interface Symptom {
  owner: string;
  field: string;
  effect: string;
  difference: Difference;
}

interface Finding extends Symptom {
  cause: Cause;
}

const MOST_CAUSES = 3;
const MODIFIER_ERROR = 0.02;
const ROUNDING_GAP = 3;
const SHARE_ERROR = 1.5;
const DAMAGE_INPUTS = new Set(['species', 'stats', 'ability', 'types', 'boosts', 'status', 'item', 'weather', 'terrain', 'weight']);
const DRAINING_EFFECTS = new Set(['PARTIALLYTRAPPED', 'LEECHSEED', 'CURSE', 'SALTCURE', 'SYRUPBOMB', 'NIGHTMARE', 'AQUARING', 'INGRAIN', 'SUBSTITUTE']);
const FORM_FIELDS = new Set(['species', 'types', 'baseTypes', 'ability', 'baseAbility', 'stats', 'weight', 'mega', 'move', 'pp', 'moveLock', 'transformed', 'maxhp']);
const ACTION_FIELDS = new Set(['pp', 'lastUsed', 'protectStreak', 'lastTarget', 'allySwitchStreak']);
const SHARED_FIELDS = new Set(['ability', 'stats']);
const PENDING_FIELDS = new Set(['savedMove', 'savedTarget']);
const EFFECT_FIELDS: Record<string, string> = {
  trapperTurns: 'partiallytrapped',
  leechSeeder: 'leechseed',
  syrupBombTurns: 'syrupbomb',
  syrupBombSource: 'syrupbomb',
  octolockSource: 'octolock',
};
const RENAMED_FIELDS: Record<string, string> = {
  substitute: 'hp',
  baseTypes: 'types',
  baseAbility: 'ability',
  restTurns: 'sleep turns',
  sleepTurns: 'sleep turns',
  toxicTurns: 'bad poison turns',
  weatherTurns: 'weather',
  terrainTurns: 'terrain',
  trickRoomTurns: 'trickRoom',
};
const PREVENTING_STATUS: Record<string, string> = { SLEEP: 'sleep', FREEZE: 'freeze', PARALYZE: 'paralysis' };
const HP_LINES = ['-damage', '-heal', '-sethp', 'faint', '-start', '-end', '-activate'];
const FORM_LINES = ['-formechange', 'detailschange', '-transform', '-mega'];
const FIELD_LINES: Record<string, string[]> = {
  hp: HP_LINES,
  boosts: ['-boost', '-unboost', '-setboost', '-swapboost', '-copyboost', '-clearboost', '-clearallboost', '-clearnegativeboost', '-clearpositiveboost', '-invertboost'],
  status: ['-status', '-curestatus', '-cureteam'],
  item: ['-item', '-enditem'],
  ability: ['-ability', '-endability', '-activate', '-mega'],
  weather: ['-weather'],
  terrain: ['-fieldstart', '-fieldend'],
  trickRoom: ['-fieldstart', '-fieldend'],
  types: ['-start', '-end', '-mega'],
  stats: [...FORM_LINES, '-activate'],
  active: ['switch', 'drag', '-swap', 'swap'],
};
const VOLATILE_LINES = ['-start', '-end', '-activate', '-singleturn', '-singlemove', '-prepare', '-mustrecharge'];
const SIDE_LINES = ['-sidestart', '-sideend', '-swapsideconditions'];
const STATUS_NAMES: Record<string, string> = { slp: 'sleep', brn: 'burn', psn: 'poison', tox: 'bad poison', par: 'paralysis', frz: 'freeze' };
export const FAILED = /^\|-(fail|miss|immune|notarget)|\[miss\]|\[notarget\]/;

const readable = (text = '') => text.replace(/^(ability|item|move): /, '');

export const statusName = (id: string): string => STATUS_NAMES[id] ?? readable(id);

const plain = (text = '') => readable(text).toLowerCase().replace(/[^a-z0-9]/g, '');

const identity = (text = '') => {
  const found = /^p([12])[ab]?: (.*)$/.exec(text);
  return found ? `${Number(found[1]) - 1}:${found[2]}` : '';
};

const isSlot = (owner: string) => owner.length > 1;

function ownerOf(names: string[][], user: string): string {
  return user && `${user[0]}:${names[Number(user[0])].indexOf(user.slice(2))}`;
}

export function segments(log: string[], { dex, names, before }: SignatureContext): Segment[] {
  const out: Segment[] = [{ cause: 'start of the turn', move: null, user: '', lines: [] }];
  for (const line of log) {
    const [, command = '', first, second] = line.split('|');
    const user = ownerOf(names, identity(first));
    const start = (cause: string, move: any = null) => out.push({ cause, move, user, lines: [] });
    if (command === '' && out.length > 1) start('end of the turn');
    else if (command === 'move') start(second, dex.moves.get(second));
    else if (command === 'switch' || command === 'drag') start('switch in');
    else if (command === 'detailschange') start(`form change to ${second.split(',')[0]}`);
    else if (command === '-mega') out.at(-1)!.cause = `Mega Evolution of ${second}`;
    else if (command === 'cant') start(`cannot move: ${second === 'slp' && before.get(user)?.resting ? 'sleep by Rest' : statusName(second)}`);
    out.at(-1)!.lines.push(line);
  }
  return out;
}

function toggledVolatiles({ expected, actual }: Difference): string[] {
  const [wanted, found] = [String(expected).split(','), String(actual).split(',')];
  return [...wanted.filter((item) => !found.includes(item)), ...found.filter((item) => !wanted.includes(item))].filter(Boolean);
}

function symptomsOf(difference: Difference): Symptom[] {
  const { name, owner } = difference;
  const symptom = (field: string, effect = ''): Symptom => ({ owner, field, effect, difference });
  if (name === 'volatiles') return toggledVolatiles(difference).map((effect) => symptom(effect, plain(effect)));
  if (name.startsWith('boost ')) return [symptom('boosts')];
  if (ACTION_FIELDS.has(name)) return [symptom('action')];
  if (RENAMED_FIELDS[name]) return [symptom(RENAMED_FIELDS[name])];
  const effect = EFFECT_FIELDS[name] ?? (name.endsWith('Turns') ? name.slice(0, -'Turns'.length) : '');
  return [effect ? symptom(`${effect.toUpperCase()} turns`, effect) : symptom(name)];
}

function independentSymptoms(found: Difference[]): Symptom[] {
  const survival = found.find(isSurvival);
  if (survival) return symptomsOf(survival);
  const symptoms = found.flatMap(symptomsOf);
  const has = (field: string) => symptoms.some((symptom) => symptom.field === field);
  const changesForm = has('species') || has('transformed');
  return symptoms.filter(({ field, difference: { name } }) => {
    if (changesForm && field !== 'species' && field !== 'transformed' && FORM_FIELDS.has(name)) return false;
    if (has('status') && field.endsWith(' turns')) return false;
    if (field.endsWith(' turns') && has(field.slice(0, -' turns'.length))) return false;
    if (has('LOCKEDMOVE') && ['CONFUSION', 'moveLock'].includes(field)) return false;
    if (has('TYPECHANGE') && field === 'types') return false;
    return !(has('active') && (name === 'volatiles' || ACTION_FIELDS.has(name)));
  });
}

function linesFor(field: string): string[] {
  return FIELD_LINES[field] ?? (FORM_FIELDS.has(field) ? FORM_LINES : VOLATILE_LINES);
}

export function sourceOf(line: string, previous = ''): string {
  const parts = line.split('|');
  const from = readable(parts.find((part) => part.startsWith('[from] '))?.slice('[from] '.length));
  if (from === 'psn' && line.includes(' tox|')) return STATUS_NAMES.tox;
  if (from) return statusName(from);
  if (['-activate', '-ability'].includes(parts[1])) return readable(parts[3]);
  const trigger = previous.split('|');
  return trigger[1] === '-ability' && trigger[4] === 'boost' ? trigger[3] : '';
}

function effectsOf(move: any): any[] {
  return [move, move.self, move.selfBoost, move.secondary?.self, ...(move.secondaries ?? [])].filter(Boolean);
}

function canCause(move: any, field: string): boolean {
  if (!move) return false;
  const effects = effectsOf(move);
  if (field === 'hp') return move.category !== 'Status' || !!move.heal || !!move.flags.heal;
  if (field === 'status' || field === 'sleep turns') return effects.some((effect) => effect.status) || move.id === 'rest';
  if (field === 'boosts') return effects.some((effect) => effect.boosts);
  if (field === 'weather' || field === 'terrain') return !!move[field];
  return field === field.toUpperCase() && effects.some((effect) => plain(effect.volatileStatus) === plain(field));
}

const hitPointsIn = (line: string) => Number(/^\|[^|]*\|[^|]*\|(\d+)/.exec(line)?.[1] ?? NaN);

function hitPointLine(lines: Mention[], before: number, gap: number): { mention: Mention; change: number; fits: boolean } | null {
  let hp = before;
  let best: { mention: Mention; change: number; fits: boolean; score: number } | null = null;
  for (const mention of lines) {
    const next = hitPointsIn(mention.line);
    if (Number.isNaN(next)) continue;
    const change = next - hp;
    hp = next;
    const fits = gap <= ROUNDING_GAP ? !!sourceOf(mention.line) : Math.abs(Math.abs(change) - gap) <= 1;
    const score = fits ? Infinity : Math.abs(change);
    if (!best || score >= best.score) best = { mention, change, fits, score };
  }
  return best;
}

function damageCause(hits: Hit[], damage: number, gap: number): string {
  if (hits.some((hit) => hit.critical !== hits[0].critical)) return 'critical hits of a multi-hit move';
  const ratio = (damage + gap) / damage;
  const error = MODIFIER_ERROR + 1 / damage;
  const modifiers = hits.flatMap((hit) => hit.modifiers);
  return modifiers.find(({ value }) => value !== 1 && Math.abs(ratio * value - 1) < error)?.name ?? '';
}

function hitPointCause(parts: Segment[], lines: Mention[], hits: Hit[], owner: string, difference: Difference, context: SignatureContext): Cause | null {
  const gap = Number(difference.expected) - Number(difference.actual);
  const received = hits.filter((hit) => hit.target === owner);
  const survived = received.filter((hit) => hit.survival);
  if (survived.length && gap === -survived.length && difference.name === 'hp') {
    const position = parts.findIndex(({ move }) => move?.id === survived[0].move);
    return { name: survived[0].survival, position: position < 0 ? parts.length : position };
  }
  const found = hitPointLine(lines, context.before.get(owner)!.hp, Math.abs(gap));
  if (!found) return null;
  const { mention, change, fits } = found;
  const failed = fits ? null : failedCause(parts, owner, 'hp', context, false);
  if (failed) return failed;
  const { position } = mention;
  const source = sourceOf(mention.line);
  if (source) return { name: source, position };
  const { cause, move } = parts[position];
  if (move?.heal && change > 0 && Math.abs(gap) === 1) return { name: 'rounding of a healing move', position };
  if (!move || change >= 0 || difference.name !== 'hp') return { name: cause, position };
  const own = received.filter((hit) => hit.move === move.id);
  return { name: (own.length && damageCause(own, -change, gap)) || cause, position };
}

function isOutOfReach(parts: Segment[], owner: string, { before, dex }: SignatureContext): boolean {
  const hides = (id: string) => !!dex.moves.get(id).condition?.onInvulnerability;
  const prepared = parts.filter(({ user, lines }) => user === owner && lines.some((line) => line.startsWith('|-prepare|')));
  return prepared.some(({ move }) => move && hides(move.id)) || !!before.get(owner)?.volatiles.some(hides);
}

const nameOf = (owner: string, { names }: SignatureContext) => (isSlot(owner) ? `${owner[0]}:${names[Number(owner[0])][Number(owner[2])]}` : owner);

function failedCause(parts: Segment[], owner: string, field: string, context: SignatureContext, stopped = field === 'hp'): Cause | null {
  const target = nameOf(owner, context);
  const ranked = parts.flatMap(({ cause, move, user, lines }, position) => {
    if (user === owner) return [];
    if (stopped && cause.startsWith('cannot move')) return [{ rank: 0, name: cause, position }];
    const failures = canCause(move, field) ? lines.filter((line) => FAILED.test(line)) : [];
    if (!failures.length) return [];
    const subjects = failures.flatMap((line) => line.split('|').slice(2).map(identity)).filter((name) => name && name !== nameOf(user, context));
    if (!subjects.includes(target)) return subjects.length ? [] : [{ rank: 1, name: cause, position }];
    const missed = failures.some((line) => line.includes('[miss]') || line.startsWith('|-miss|'));
    return [{ rank: 2, name: missed && isOutOfReach(parts, owner, context) ? 'semi-invulnerable target' : cause, position }];
  });
  const highest = ranked.filter(({ rank }) => rank === Math.max(...ranked.map((candidate) => candidate.rank)));
  return new Set(highest.map(({ name }) => name)).size === 1 ? highest[0] : null;
}

function fieldEffectCause({ log }: Evidence, owner: string, { expected, actual }: Difference, context: SignatureContext, position: number): Cause | null {
  const { before, names, dex } = context;
  const own = before.get(owner)!;
  const gap = Number(actual) - Number(expected);
  const current = new Map<string, number>();
  for (const line of log) {
    const next = hitPointsIn(line);
    if (Number.isNaN(next)) continue;
    const other = ownerOf(names, identity(line.split('|')[2]));
    const { hp, maxhp } = before.get(other)!;
    const change = next - (current.get(other) ?? hp);
    current.set(other, next);
    const source = line.includes('|[from] ') ? sourceOf(line) : '';
    const everywhere = ['Weather', 'Terrain'].includes(dex.conditions.get(source).effectType);
    if (everywhere && other !== owner && change * gap > 0 && Math.abs(gap - (change / maxhp) * own.maxhp) <= SHARE_ERROR) return { name: source, position };
  }
  return null;
}

function moveCause(parts: Segment[], owner: string, field: string, mentions: (line: string) => boolean, context: SignatureContext): Cause | null {
  const position = parts.findLastIndex((part) =>
    (field !== 'hp' || part.user !== owner) && canCause(part.move, field) && part.lines.some((line) => mentions(line) && !FAILED.test(line)));
  return position < 0 ? failedCause(parts, owner, field, context) : { name: parts[position].cause, position };
}

function flinchBefore(parts: Segment[], position: number, owner: string): Segment | undefined {
  return parts.slice(0, position).findLast(({ move, user }) =>
    move && user[0] !== owner[0] && effectsOf(move).some((effect) => effect.volatileStatus === 'flinch'));
}

function endingOf(lines: string[], user: Segment | undefined): string {
  if (lines.some((line) => line.endsWith('|[fatigue]'))) return ' ended by fatigue';
  return user?.move && user.lines.some((line) => FAILED.test(line)) ? ' ended by a failed use' : '';
}

function actionCause(parts: Segment[], owner: string, { name, expected, actual }: Difference, facts?: PokemonFacts): Cause | null {
  const position = parts.findLastIndex((part) => part.user === owner);
  if (name === 'pp' && Number(actual) > Number(expected)) {
    const status = PREVENTING_STATUS[facts?.status ?? ''];
    if (status) return { name: `cannot move: ${status}`, position };
    if (facts?.volatiles.includes('CONFUSION')) return { name: 'confusion', position };
    const flinch = flinchBefore(parts, position, owner);
    if (flinch) return { name: `flinch by ${flinch.cause}`, position };
  }
  return position < 0 ? null : { name: parts[position].cause, position };
}

function evidenceOf(line: string, field: string): boolean {
  return field !== 'ability' || !line.startsWith('|-ability|') || line.includes('[from]');
}

function causeOf(parts: Segment[], evidence: Evidence, symptom: Symptom, context: SignatureContext): Cause {
  const { log, hits } = evidence;
  const { owner, field, effect, difference } = symptom;
  if (PENDING_FIELDS.has(field)) return { name: 'pending move', position: parts.length };
  const facts = context.before.get(owner);
  const action = field === 'action' ? actionCause(parts, owner, difference, facts) : null;
  if (action) return action;
  if (effect && field.endsWith(' turns')) return { name: effect, position: parts.length };
  const name = nameOf(owner, context);
  const standing = field === 'moveLock' ? 'lockedmove' : effect;
  if (standing && facts?.volatiles.includes(standing.toUpperCase())) {
    const own = log.filter((line) => identity(line.split('|')[2]) === name);
    const ending = standing === 'lockedmove' ? endingOf(own, parts.findLast((part) => part.user === owner)) : '';
    return { name: `${standing}${ending}`, position: parts.length };
  }
  const wanted = isSlot(owner) ? linesFor(field) : [...SIDE_LINES, ...linesFor(field)];
  const subjects = (line: string) =>
    line.split('|').slice(2).map((part) => identity(SHARED_FIELDS.has(field) ? part.replace('[of] ', '') : part));
  const mentions = (line: string) => !isSlot(owner) || subjects(line).includes(name);
  const lines = parts.flatMap((part, position) =>
    part.lines
      .filter((line) => wanted.includes(line.split('|')[1]) && mentions(line) && evidenceOf(line, field))
      .filter((line) => !effect || line.split('|').slice(2).some((part) => plain(part) === effect))
      .map((line) => ({ line, position })));
  if (field === 'hp') {
    const cause = hitPointCause(parts, lines, hits, owner, difference, context) ?? fieldEffectCause(evidence, owner, difference, context, parts.length);
    if (cause) return cause;
  } else if (lines.length) {
    const { line, position } = lines.at(-1)!;
    const all = parts[position].lines;
    const source = sourceOf(line, all[all.indexOf(line) - 1]);
    if (field === 'weight' && line.startsWith('|-mega')) return { name: 'Mega Evolution', position };
    const copied = field === 'ability' && context.dex.moves.get(source).exists && parts[position].move?.name !== source;
    if (source || field !== 'item') return { name: copied ? `${source} without the move` : source || parts[position].cause, position };
  }
  if (field === 'item') return { name: String(difference.expected === 'NONE' ? difference.actual : difference.expected), position: parts.length };
  if (field === 'moveLock') {
    const position = parts.findLastIndex((part) => part.user === owner);
    if (position >= 0) return { name: parts[position].cause, position };
  }
  const cause = moveCause(parts, owner, field, mentions, context);
  if (cause) return cause;
  const unseen = field === 'boosts' ? `unseen effect on ${facts!.ability}` : effect;
  return { name: unseen || 'no visible cause', position: parts.length, unseen: true };
}

function isConsequence(finding: Finding, findings: Finding[], part: Segment | undefined): boolean {
  const { owner, field, cause } = finding;
  if (cause.unseen && field !== 'action') return findings.some((other) => other.field === 'action');
  if (!part) return false;
  return findings.some((other) => {
    if (other === finding) return false;
    if (isSurvival(other.difference)) return other.owner === part.user && owner !== part.user && other.cause.position < cause.position;
    if (other.field === field) return false;
    if (other.field === 'action') return other.owner === part.user || (field === 'hp' && other.owner === owner);
    if (field !== 'hp' || !part.move) return false;
    if (DRAINING_EFFECTS.has(other.field)) return other.owner === owner;
    return DAMAGE_INPUTS.has(other.field) && ['', owner, part.user].includes(other.owner);
  });
}

function signOf(field: string, { name, actual }: Difference): string {
  if (name !== 'volatiles') return '';
  return String(actual).split(',').includes(field) ? '+' : '-';
}

export function outcomeCauses(evidence: Evidence, found: Difference[], context: SignatureContext): CauseGroup[] {
  if (!found.length) return [{ signature: 'outcome: the engine has no outcome', differences: [] }];
  const parts = segments(evidence.log, context);
  const symptoms = [...Map.groupBy(found, ({ owner }) => owner).values()].flatMap(independentSymptoms);
  const findings = symptoms.map((symptom): Finding => ({ ...symptom, cause: causeOf(parts, evidence, symptom, context) }));
  const original = findings.filter((finding) => !isConsequence(finding, findings, parts[finding.cause.position]));
  const groups = new Map<string, { position: number; differences: Difference[] }>();
  for (const { cause: { name, position }, field, difference } of original.length ? original : findings) {
    const key = `${name}: ${signOf(field, difference)}${field}`;
    const group = groups.get(key) ?? { position, differences: [] };
    group.position = Math.min(group.position, position);
    if (!group.differences.includes(difference)) group.differences.push(difference);
    groups.set(key, group);
  }
  const sorted = [...groups].sort(([, a], [, b]) => a.position - b.position);
  return sorted.slice(0, sorted.length > MOST_CAUSES ? 1 : MOST_CAUSES).map(([key, group]) => ({
    signature: `outcome: ${key}`,
    differences: group.differences,
  }));
}

export function mainCause(causes: CauseGroup[]): CauseGroup {
  return causes.find(({ signature }) => signature.endsWith(': action')) ?? causes[0];
}

export function failureSignature(kind: string, message: string): string {
  const ended = kind === 'crash' && message.startsWith('ended ');
  return `engine-${kind}: ${ended ? 'the process ended' : message.replace(/:\d+$/, '').replace(/-?\d+(\.\d+)?/g, 'N')}`;
}

const moveOf = (option: string) => option.split(',')[0];

function optionCause(option: string, others: Set<string>, blocks: Blocks): string {
  const move = moveOf(option);
  if (move.startsWith('switch ')) return blocks.switches ? `switch blocked by ${blocks.switches}` : 'switch';
  const known = [...others].some((other) => moveOf(other) === move);
  if (known) return blocks.charging === move ? 'target of a charging move' : `target of ${move}`;
  const base = move.replace(/-mega$/, '');
  if (base !== move && [...others].some((other) => moveOf(other) === base)) return 'Mega Evolution';
  const block = blocks.moves.get(base);
  return block ? `move blocked by ${block}` : base;
}

export function optionsSignatures(expected: string[], actual: string[], blocks: Blocks[]): string[] {
  const causes = new Set<string>();
  for (const slot of [0, 1]) {
    const [wanted, found] = [expected, actual].map((options) => new Set(options.map((option) => option.split(';')[slot] ?? option)));
    const extra = [...found].filter((option) => !wanted.has(option));
    for (const option of extra) causes.add(`extra ${optionCause(option, wanted, blocks[slot])}`);
    const missing = [...wanted].filter((option) => !found.has(option) && !(option === 'struggle' && extra.length));
    for (const option of missing) causes.add(`missing ${optionCause(option, found, blocks[slot])}`);
  }
  return causes.size ? [...causes].sort().map((cause) => `options: ${cause}`) : ['options: combination of the two slots'];
}
