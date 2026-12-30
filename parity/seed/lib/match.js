const { parseState, flatten } = require('./parse');

function tolerance(damage, mon, loose) {
  const own = damage[mon] || { move: 0, other: 0 };
  let all = 0;
  for (const value of Object.values(damage)) all += value.move;
  const [self, others] = loose ? [0.09, 0.05] : [0.02, 0.012];
  return 3 + Math.ceil(self * own.move + others * all);
}

const empty = (value) => value === undefined || value === false;

function diff(expected, actual, damage, loose) {
  const out = [];
  for (const key of new Set([...Object.keys(expected.strict), ...Object.keys(actual.strict)])) {
    const a = expected.strict[key];
    const b = actual.strict[key];
    if (a === b || (empty(a) && empty(b))) continue;
    out.push([key, a, b]);
  }
  for (const key of new Set([...Object.keys(expected.hp), ...Object.keys(actual.hp)])) {
    const a = expected.hp[key];
    const b = actual.hp[key];
    const x = a ? a.value : 0;
    const y = b ? b.value : 0;
    if (x === y) continue;
    if (!a || !b || (x === 0) !== (y === 0) || Math.abs(x - y) > tolerance(damage, a.mon, loose)) out.push([key, x, y]);
  }
  return out;
}

function softDiff(expected, actual) {
  const out = [];
  for (const key of new Set([...Object.keys(expected.soft), ...Object.keys(actual.soft)])) {
    if (expected.soft[key] !== actual.soft[key]) out.push([key, expected.soft[key], actual.soft[key]]);
  }
  return out;
}

const flat = (text) => flatten(parseState(text));

function best(expected, branches, damage) {
  for (const loose of [false, true]) {
    let found = null;
    branches.forEach((branch, index) => {
      branch.flat ||= flat(branch.text);
      if (diff(expected, branch.flat, damage, loose).length) return;
      const soft = softDiff(expected, branch.flat);
      if (!found || soft.length < found.soft.length) found = { index, soft, loose, pct: branch.pct };
    });
    if (found) return found;
  }
  return null;
}

function nearest(expected, branches, damage) {
  let found = null;
  branches.forEach((branch, index) => {
    branch.flat ||= flat(branch.text);
    const diffs = diff(expected, branch.flat, damage, true);
    if (!found || diffs.length < found.diffs.length) found = { index, diffs, pct: branch.pct };
  });
  return found;
}

module.exports = { diff, softDiff, flat, best, nearest };
