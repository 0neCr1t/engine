import {readFileSync, writeFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';

const root = resolve(process.argv[2] ?? '');
const revision = '7aa073fb2e466ad984fa24619312f87e42543a46';
const git = (...args) => execFileSync('git', ['-C', root, ...args], {encoding: 'utf8'}).trim();
if (git('rev-parse', '--show-prefix')) throw Error(`${root} is not the root of a Git checkout`);
const actualRevision = git('rev-parse', 'HEAD');
if (actualRevision !== revision) throw Error(`Expected Showdown revision ${revision}, found ${actualRevision}`);
const changes = git('status', '--porcelain');
if (changes) throw Error(`The Showdown checkout has uncommitted changes:\n${changes}`);
const load = async path => import(pathToFileURL(join(root, path)).href);
const {Pokedex} = await load('data/pokedex.ts');
const {Aliases} = await load('data/aliases.ts');
const mods = {};
for (const gen of [4, 5, 6, 7, 8]) mods[gen] = (await load(`data/mods/gen${gen}/pokedex.ts`)).Pokedex;
const rust = readFileSync('src/pokemon.rs', 'utf8');
const names = rust.match(/PokemonName\s*\{([\s\S]*?)\n    \},/)[1].match(/\b[A-Z][A-Z0-9]*\b/g);
const id = s => s.toLowerCase().replace(/[^a-z0-9]/g, '');
const entries = [];
const originalForms = [];
const engineNames = new Map(names.map(name => [id(name), name]));
for (const name of names) {
  if (name === 'NONE') { entries.push({name, stats: null}); continue; }
  let key = id(name);
  if (!Pokedex[key]) key = id(Aliases[key] ?? '');
  let base = Pokedex[key];
  const original = typeof base?.battleOnly === 'string' ? base.battleOnly
    : !base?.battleOnly && /^(Mega|Primal)/.test(base?.forme) ? base.baseSpecies : null;
  if (original && engineNames.has(id(original))) originalForms.push([name, engineNames.get(id(original))]);
  if (base?.isCosmeticForme && !base.baseStats) {
    key = id(base.baseSpecies);
    base = Pokedex[key];
  }
  if (!base?.baseStats) throw Error('Unresolved species: ' + name);
  const stats = {};
  for (const gen of [4, 5, 6, 7, 8, 9]) {
    let value = base.baseStats;
    for (let g = 8; g >= gen; g--) value = mods[g]?.[key]?.baseStats ?? value;
    stats[gen] = [value.atk, value.def];
  }
  entries.push({name, stats});
}
let out = 'use crate::pokemon::PokemonName;\n\n';
out += 'pub(crate) fn beat_up_base_stats(species: PokemonName) -> Option<(u8, u8)> {\n';
out += '    match species {\n        PokemonName::NONE => None,\n';
for (const {name, stats} of entries.slice(1)) {
  const groups = new Map();
  for (const gen of [4, 5, 6, 7, 8, 9]) {
    const pair = stats[gen].join(', ');
    if (!groups.has(pair)) groups.set(pair, []);
    groups.get(pair).push(gen);
  }
  const base = stats[9].join(', ');
  if (groups.size === 1) out += `        PokemonName::${name} => Some((${base})),\n`;
  else {
    out += `        PokemonName::${name} => {\n`;
    for (const [pair, gens] of groups) {
      if (pair === base) continue;
      const features = gens.map(g => `feature = "gen${g}"`).join(', ');
      out += `            #[cfg(any(${features}))]\n            { return Some((${pair})); }\n`;
    }
    out += `            #[allow(unreachable_code)]\n            { Some((${base})) }\n        },\n`;
  }
}
out += '    }\n}\n';
out += '\npub(crate) fn beat_up_original_species(species: PokemonName) -> PokemonName {\n    match species {\n';
for (const [form, original] of originalForms) out += `        PokemonName::${form} => PokemonName::${original},\n`;
out += '        _ => species,\n    }\n}\n';
writeFileSync('src/genx/beat_up_stats.rs', out);
execFileSync(process.env.RUSTFMT ?? 'rustfmt', ['--edition', '2018', 'src/genx/beat_up_stats.rs']);
console.log('Generated', entries.length - 1, 'species');
