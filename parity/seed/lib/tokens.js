function tokens(pre, outcome) {
  const out = new Set();
  for (const line of outcome.log) {
    const parts = line.split('|');
    const kind = parts[1];
    if (kind === 'move') out.add(`move:${parts[3]}`);
    else if (kind === 'cant') out.add(`cant:${parts[3]}`);
    else if (kind === '-miss' || kind === '-fail' || kind === '-crit' || kind === 'faint' || kind === 'switch' || kind === 'drag' || kind === '-immune') out.add(kind);
    else if (kind === '-enditem' || kind === '-item') out.add(`item:${parts[3]}`);
    else if (kind === '-ability' || kind === '-endability') out.add(`ability:${parts[3]}`);
    else if (kind === '-activate' || kind === '-start' || kind === '-end' || kind === '-singleturn' || kind === '-singlemove' || kind === '-sidestart' || kind === '-fieldstart' || kind === '-weather') {
      out.add(`${kind}:${(parts[3] || parts[2] || '').replace(/^(move|ability|item): /, '')}`);
    } else if (kind === '-formechange' || kind === 'detailschange' || kind === '-mega') out.add(kind);
    for (const part of parts) {
      const match = /^\[from\] (ability|item|move): (.*)$/.exec(part);
      if (match) out.add(`${match[1]}:${match[2]}`);
    }
  }
  for (const side of pre.sides) {
    for (const slot of side.slots) {
      const mon = side.pokemon[slot.active];
      if (mon.hp <= 0) continue;
      out.add(`has-ability:${mon.ability}`);
      out.add(`has-item:${mon.item}`);
      if (mon.status !== 'NONE') out.add(`has-status:${mon.status}`);
      for (const name of slot.volatiles) out.add(`has-vol:${name}`);
    }
    for (const [name, value] of Object.entries(side.conditions)) {
      if (value && name !== 'protect' && name !== 'toxiccount') out.add(`has-sc:${name}`);
    }
  }
  if (pre.weather !== 'NONE') out.add(`has-weather:${pre.weather}`);
  if (pre.terrain !== 'NONE') out.add(`has-terrain:${pre.terrain}`);
  if (pre.room) out.add('has-trickroom');
  return out;
}

module.exports = tokens;
