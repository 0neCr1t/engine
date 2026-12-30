const fs = require('fs');
const tokens = require('./lib/tokens');
const { parseState } = require('./lib/parse');
const known = require('./lib/known');
const flags = process.argv.slice(2).filter((a) => a.startsWith('--'));
const dirs = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const generic = (key) => key.replace(/^s\d\./, '').replace(/^m\d\./, 'mon.').replace(/^a\d\./, 'slot.').replace(/(move|pp|disabled)\d$/, '$1');
const signature = (diffs) => [...new Set((diffs || []).map(([k, a]) => generic(k) + (k.includes('.vol.') ? (a ? '(sd)' : '(eng)') : '')))].sort().join(' ');
const byCause = new Map();
const unknown = new Map();
const token = new Map();
let total = 0;
for (const dir of dirs) {
  for (const line of fs.readFileSync(`${dir}/events.jsonl`, 'utf8').split('\n')) {
    if (!line.includes('"kind":"divergence"')) continue;
    const e = JSON.parse(line);
    if (flags.includes('--traj') && !e.trajectory) continue;
    total++;
    const set = tokens(parseState(e.converted), e);
    const sig = signature(e.diffs);
    const hit = known.find((cause) => cause.test({ tokens: set, sig, diffs: e.diffs || [], text: e.log.join('\n') }));
    const key = hit ? hit.id : 'SIN CLASIFICAR';
    byCause.set(key, (byCause.get(key) || 0) + 1);
    if (!hit) {
      const entry = unknown.get(sig) || { n: 0, ids: [], traj: 0 };
      entry.n++;
      if (e.trajectory) entry.traj++;
      if (!entry.ids.includes(e.id)) entry.ids.push(e.id);
      unknown.set(sig, entry);
      for (const name of set) token.set(name, (token.get(name) || 0) + 1);
    }
  }
}
console.log('total', total);
for (const [key, n] of [...byCause].sort((a, b) => b[1] - a[1])) console.log(`${n}\t${key}`);
console.log('--- firmas sin clasificar');
for (const [key, e] of [...unknown].sort((a, b) => b[1].n - a[1].n).slice(0, 45)) console.log(`${e.n}\t${e.traj}\t${key.slice(0, 160)}\t${e.ids.slice(0, 4).join(' ')}`);
console.log('--- tokens');
console.log([...token].sort((a, b) => b[1] - a[1]).filter(([k]) => /^(move|ability|item|-|cant)/.test(k)).slice(0, 60).map(([k, n]) => `${k}=${n}`).join(' | '));
