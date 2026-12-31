import {writeFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {createRequire} from 'node:module';
import {execFileSync} from 'node:child_process';

const root = resolve(process.argv[2] ?? '');
const revision = '7aa073fb2e466ad984fa24619312f87e42543a46';
const git = (...args) => execFileSync('git', ['-C', root, ...args], {encoding: 'utf8'}).trim();
if (git('rev-parse', '--show-prefix')) throw Error(`${root} is not the root of a Git checkout`);
const actualRevision = git('rev-parse', 'HEAD');
if (actualRevision !== revision) throw Error(`Expected Showdown revision ${revision}, found ${actualRevision}`);
const changes = git('status', '--porcelain');
if (changes) throw Error(`The Showdown checkout has uncommitted changes:\n${changes}`);
const {Dex} = createRequire(import.meta.url)(join(root, 'dist/sim/dex.js'));

const flagNames = ['bite', 'bullet', 'charge', 'contact', 'heal', 'powder', 'protect', 'pulse', 'punch',
  'recharge', 'reflectable', 'slicing', 'sound', 'wind'];
const userTargets = new Set(['self', 'allySide', 'allyTeam', 'adjacentAllyOrSelf', 'allies', 'adjacentAlly']);
const side = target => userTargets.has(target) ? 'User' : 'Opponent';
const number = value => String(Math.round(value * 100) / 100);
const fraction = value => value ? number(value[0] / value[1]) : '-';
const list = (values, separator) => values.length ? values.sort().join(separator) : '-';
const stages = values => Object.entries(values ?? {})
  .map(([stat, amount]) => `${stat}${amount > 0 ? '+' : ''}${amount}`);
const boosts = (target, values) => stages(values).map(stage => `${target}:${stage}`);
const secondary = effect => {
  const chance = number(effect.chance ?? 100);
  const results = [];
  for (const [target, source] of [['Opponent', effect], ['User', effect.self ?? {}]]) {
    if (source.boosts) results.push(`${chance}:${target}:boost=${list(stages(source.boosts), ',')}`);
    if (source.status) results.push(`${chance}:${target}:status=${source.status}`);
    if (source.volatileStatus) results.push(`${chance}:${target}:volatile=${source.volatileStatus}`);
  }
  return results.length ? results : [`${chance}:Opponent:code`];
};

for (const gen of [1, 2, 3]) {
  const dex = Dex.mod(`gen${gen}`);
  const ids = new Set(dex.moves.all()
    .filter(move => move.gen <= gen && move.isNonstandard !== 'CAP')
    .map(move => move.id));
  const lines = [...ids].sort().map(id => {
    const move = dex.moves.get(id);
    const flags = flagNames.filter(flag => move.flags[flag]);
    if (move.forceSwitch) flags.push('drag');
    if (move.selfSwitch) flags.push('pivot');
    return [
      move.id.toUpperCase(),
      move.basePower,
      move.accuracy === true ? 100 : move.accuracy,
      move.priority,
      fraction(move.drain),
      fraction(move.recoil),
      list(flags, ','),
      list([
        ...boosts(side(move.target), move.boosts),
        ...boosts('User', move.self?.boosts),
        ...boosts('User', move.selfBoost?.boosts),
      ], ','),
      move.status ? `${side(move.target)}:${move.status}` : '-',
      list((move.secondaries ?? []).flatMap(secondary), ';'),
    ].join('|');
  });
  writeFileSync(`tests/fixtures/gen${gen}_move_data.txt`, lines.join('\n') + '\n');
  console.log(`gen${gen}: ${lines.length} moves`);
}
