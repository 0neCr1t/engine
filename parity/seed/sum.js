const fs = require('fs');
const dirs = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const generic = (key) => key.replace(/^s\d\./, '').replace(/^m\d\./, 'mon.').replace(/^a\d\./, 'slot.').replace(/(move|pp|disabled)\d$/, '$1');
const tally = {};
const add = (group, key, id) => {
  const entry = ((tally[group] ||= {})[key] ||= { n: 0, ids: [] });
  entry.n++;
  if (entry.ids.length < 6) entry.ids.push(id);
};
for (const dir of dirs) {
  for (const line of fs.readFileSync(`${dir}/events.jsonl`, 'utf8').split('\n')) {
    if (!line) continue;
    const e = JSON.parse(line);
    if (e.kind === 'divergence') {
      const sig = [...new Set((e.diffs || []).map(([k, a]) => generic(k) + (k.includes('.vol.') ? (a ? '(sd)' : '(eng)') : '')))].sort().join(' ');
      add(e.trajectory ? 'div-traj' : 'div-single', sig, e.id);
    } else if (e.kind === 'soft') {
      for (const [k, a, b] of e.diffs) add('soft', `${generic(k)} sd=${/timed|Source/.test(k) ? '*' : a} eng=${/timed|Source/.test(k) ? '*' : b}`, e.id);
    } else if (e.kind === 'options') {
      for (const list of e.trajectory ? [e.own] : []) for (const [sd, eng] of list) add('opt-traj', `sd:${sd.slice(0, 2).join(' ')} eng:${eng.slice(0, 2).join(' ')}`, e.id);
    } else add(e.kind, String(e.message || '').slice(0, 150), e.id);
  }
}
for (const [group, entries] of Object.entries(tally)) {
  const rows = Object.entries(entries).sort((a, b) => b[1].n - a[1].n);
  console.log(`== ${group} ${rows.reduce((s, r) => s + r[1].n, 0)}`);
  for (const [key, { n, ids }] of rows.slice(0, 60)) console.log(`${n}\t${key.slice(0, 200)}\t${ids.slice(0, 4).join(' ')}`);
}
