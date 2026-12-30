const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const readline = require('readline');
const teams = require('./lib/teams');
const rngs = require('./lib/rng');
const convert = require('./lib/convert');
const play = require('./lib/play');
const match = require('./lib/match');
const { parseState } = require('./lib/parse');

const args = Object.fromEntries(process.argv.slice(2).map((arg) => {
  const [key, value] = arg.replace(/^--/, '').split('=');
  return [key, value === undefined ? true : value];
}));
const formatId = args.format || 'gen9championsvgc2026regmd';
const games = Number(args.games || 5);
const first = Number(args.first || 0);
const samples = Number(args.samples || 5);
const maxTurns = Number(args.turns || 12);
const seed = Number(args.seed || 1);
const outDir = path.resolve(args.out || 'runs/test');
const exe = process.env.HARNESS || path.resolve(__dirname, 'bridge/target/release', process.platform === 'win32' ? 'parity-bridge.exe' : 'parity-bridge');
fs.mkdirSync(outDir, { recursive: true });
const exclude = new Set(args.exclude ? fs.readFileSync(path.resolve(args.exclude), 'utf8').split(/\s+/).filter(Boolean) : []);
const pools = teams.build(formatId, { missingItems: false, exclude });
play.patchConditions(pools.format.mod);
const events = fs.openSync(path.join(outDir, 'events.jsonl'), 'w');
const emit = (event) => fs.writeSync(events, `${JSON.stringify(event)}\n`);

const child = spawn(exe, [], { stdio: ['pipe', 'pipe', 'inherit'] });
const waiting = [];
readline.createInterface({ input: child.stdout }).on('line', (line) => waiting.shift()(JSON.parse(line)));
const ask = (...parts) => new Promise((resolve) => {
  waiting.push(resolve);
  child.stdin.write(`${parts.join('\t')}\n`);
});

const stats = {
  games: 0, steps: 0, outcomes: 0, matched: 0, diverged: 0, trajectoryOnly: 0, resyncs: 0, optionTrajectory: 0, optionSingle: 0,
  illegal: 0, errors: 0, roundTrip: 0, softNew: 0, chainTurns: {}, turns: 0, forced: 0,
};

function weight(option) {
  let total = 1;
  for (const part of option.parts) {
    if (part.kind === 'switch') total *= 0.2;
    else if (part.kind === 'move') {
      let w = teams.TIMED_MOVES.has(part.id) ? 3 : 1;
      if (part.category && part.category !== 'Status') w = Math.max(w, part.loc < 0 ? 0.05 : 1.3);
      if (part.loc < 0 && part.category === 'Status') w *= 0.3;
      if (part.mega) w *= 2;
      total *= w;
    }
  }
  return total;
}

function attempts(before, battle, base, chosen, roster) {
  const next = { ...base.attempt };
  battle.sides.forEach((side, n) => {
    for (const pokemon of side.pokemon) {
      const key = `${n}:${roster[n][pokemon.set.name]}`;
      if (pokemon.activeMoveActions === 0) delete next[key];
      else if (pokemon.activeMoveActions > (before[key] || 0) && chosen[key] !== undefined) next[key] = chosen[key];
    }
  });
  return next;
}

function hpLine(text) {
  const state = parseState(text);
  return state.sides.map((side) => [...side.pokemon.map((p) => p.hp), side.slots[0].sub, side.slots[1].sub].join(',')).join(',');
}

const wrapBranches = (result) => (result.b || []).map(([pct, text]) => ({ pct, text }));
const missing = (from, other) => from.filter((item) => !other.includes(item));

async function runGame(gameIndex) {
  const rng = rngs.make(seed * 100003 + gameIndex);
  const battle = new play.Battle({ formatid: formatId, seed: [seed % 65536, gameIndex % 65536, 77, 1234].join(',') });
  battle.setPlayer('p1', { name: 'A', team: play.Teams.pack(teams.randomTeam(rng, pools)) });
  battle.setPlayer('p2', { name: 'B', team: play.Teams.pack(teams.randomTeam(rng, pools)) });
  const roster = battle.sides.map((side) => Object.fromEntries(side.pokemon.map((p, i) => [p.set.name, i])));
  const benchText = battle.sides.map((side) => side.pokemon.map((p) => convert.pokemonText(p)));
  let base = { roster, benchText, preview: true, attempt: {} };
  let live = battle;
  let snapshot = JSON.stringify(live.toJSON());
  let step = 0;
  let chainStart = 0;
  let chainSteps = 0;
  let history = [];
  let knownSoft = new Set();
  let needLoad = true;
  const closeChain = (turn) => {
    const length = Math.max(0, turn - chainStart);
    stats.chainTurns[length] = (stats.chainTurns[length] || 0) + 1;
  };
  while (!live.ended && live.turn <= maxTurns && step < maxTurns * 3) {
    const id = `${seed}-${gameIndex}-${step}`;
    const ctx = { ...base, forceKind: play.forceKind(live) };
    const converted = convert.stateText(ctx, live);
    if (needLoad) {
      const loaded = await ask('L', id, converted);
      if (loaded.err || loaded.panic) {
        stats.errors++;
        emit({ id, kind: 'load-error', message: loaded.err || loaded.panic, pre: converted });
        return;
      }
      needLoad = false;
      chainStart = live.turn;
      chainSteps = 0;
      history = [];
      knownSoft = new Set();
    }
    let sdChoices;
    let engineChoices;
    let legal = null;
    if (live.requestState === 'teampreview') {
      sdChoices = [];
      engineChoices = [];
      for (const side of live.sides) {
        const order = rng.shuffle([0, 1, 2, 3, 4, 5]);
        const picked = [...order.slice(0, 2).sort((a, b) => a - b), ...order.slice(2, 4).sort((a, b) => a - b)];
        sdChoices.push(`team ${picked.map((i) => i + 1).join('')}`);
        engineChoices.push(picked.map((i) => side.pokemon[i].species.id).join(','));
      }
    } else {
      const options = live.sides.map((side) => play.jointOptions(live, side));
      if (options.some((list) => !list.length)) return;
      const picks = options.map((list) => rng.weighted(list, weight));
      sdChoices = picks.map((pick) => pick.sd);
      engineChoices = picks.map((pick) => pick.eng);
      legal = options.map((list) => list.map((option) => option.eng));
      base = { ...base, picks };
      if (live.requestState === 'switch') stats.forced++;
    }
    const before = {};
    const chosen = {};
    live.sides.forEach((side, n) => {
      for (const pokemon of side.pokemon) before[`${n}:${roster[n][pokemon.set.name]}`] = pokemon.activeMoveActions;
      (base.picks ? base.picks[n].parts : []).forEach((part, slot) => {
        const pokemon = side.active[slot];
        if (part.kind !== 'move' || !pokemon) return;
        const index = pokemon.moveSlots.findIndex((move) => move.id === part.id);
        if (index >= 0) chosen[`${n}:${roster[n][pokemon.set.name]}`] = index;
      });
    });
    const result = await ask('S', id, '-', engineChoices[0], engineChoices[1], '1');
    const broken = result.err || result.panic || result.aerr;
    if (broken) {
      stats.errors++;
      emit({ id, kind: 'engine-error', message: broken, choices: engineChoices, converted, history });
    }
    if (result.rt === false) {
      stats.roundTrip++;
      emit({ id, kind: 'round-trip', choices: engineChoices, own: result.own, history });
    }
    let reference = null;
    const askReference = async () => (reference ||= await ask('G', id, converted, engineChoices[0], engineChoices[1], '1'));
    if (!broken && legal) {
      const lists = [result.o1, result.o2];
      const own = lists.map((list, n) => [missing(legal[n], list), missing(list, legal[n])]);
      if (own.some(([a, b]) => a.length || b.length) || !result.l1 || !result.l2) {
        const other = await askReference();
        const conv = [other.o1 || [], other.o2 || []].map((list, n) => [missing(legal[n], list), missing(list, legal[n])]);
        const trajectory = JSON.stringify(conv) !== JSON.stringify(own);
        stats[trajectory ? 'optionTrajectory' : 'optionSingle']++;
        if (!result.l1 || !result.l2) stats.illegal++;
        emit({ id, kind: 'options', trajectory, own, conv, l1: result.l1, l2: result.l2, choices: engineChoices, ownPre: result.own, converted, history });
      }
    }
    const branches = wrapBranches(result);
    let continuation = null;
    let fallback = null;
    const seen = new Set();
    for (let k = 0; k < samples; k++) {
      const { battle: copy, gross } = play.restore(snapshot, ((seed * 1000003 + gameIndex) * 1009 + step) * 4099 + k);
      const logStart = copy.log.length;
      const idle = copy.sides.map((side) => !!(side.activeRequest && side.activeRequest.wait));
      const okOne = idle[0] || copy.choose('p1', sdChoices[0]);
      const okTwo = idle[1] || copy.choose('p2', sdChoices[1]);
      if (!okOne || !okTwo) {
        emit({ id, kind: 'sd-rejected', sdChoices, error: [copy.p1.choice.error, copy.p2.choice.error] });
        return;
      }
      const nextBase = { roster, benchText, preview: false, attempt: attempts(before, copy, base, chosen, roster) };
      const post = convert.stateText({ ...nextBase, forceKind: play.forceKind(copy) }, copy);
      const log = copy.log.slice(logStart).filter((line) => !/^\|(t:\||split|$)/.test(line));
      const next = { battle: copy, base: nextBase, post, log };
      fallback ||= next;
      if (seen.has(post)) continue;
      seen.add(post);
      stats.outcomes++;
      const damage = {};
      for (const [key, value] of Object.entries(gross)) {
        const [n, name] = key.split(/:(.*)/s);
        damage[`${n}:${roster[n][name]}`] = value;
      }
      const expected = match.flat(post);
      const found = broken ? null : match.best(expected, branches, damage);
      if (found) {
        stats.matched++;
        if (!continuation) continuation = { ...next, found };
        const fresh = found.soft.filter(([key, a, b]) => !knownSoft.has(`${key}|${a}|${b}`) && !knownSoft.has(key));
        if (fresh.length) {
          stats.softNew++;
          emit({ id, kind: 'soft', chainSteps, taken: continuation.post === post, diffs: fresh, choices: engineChoices, log, converted, ownPre: result.own, post });
        }
        continue;
      }
      if (broken) continue;
      stats.diverged++;
      const other = await askReference();
      const otherBranches = wrapBranches(other);
      const otherFound = match.best(expected, otherBranches, damage);
      const near = match.nearest(expected, branches, damage);
      const otherNear = otherFound ? null : match.nearest(expected, otherBranches, damage);
      const trajectory = !!otherFound;
      if (trajectory) stats.trajectoryOnly++;
      emit({
        id, kind: 'divergence', trajectory, k, chainSteps, turn: live.turn, request: live.requestState, choices: engineChoices,
        diffs: near ? near.diffs : null, conv: otherNear ? otherNear.diffs : null,
        preSoft: match.softDiff(match.flat(converted), match.flat(result.own)),
        preStrict: match.diff(match.flat(converted), match.flat(result.own), {}, false),
        log, ownPre: result.own, converted, post, history,
      });
    }
    history = [...history.slice(-14), { step, turn: live.turn, choices: engineChoices, log: (continuation || fallback).log }];
    if (continuation) {
      const picked = await ask('P', id, continuation.found.index, hpLine(continuation.post));
      if (picked.err || picked.panic) {
        stats.errors++;
        needLoad = true;
      }
      knownSoft = new Set(continuation.found.soft.flatMap(([key, a, b]) => [`${key}|${a}|${b}`, key]));
      chainSteps++;
    } else {
      stats.resyncs++;
      closeChain(live.turn);
      needLoad = true;
    }
    const chosenNext = continuation || fallback;
    live = chosenNext.battle;
    base = chosenNext.base;
    snapshot = JSON.stringify(live.toJSON());
    step++;
    stats.steps++;
  }
  closeChain(live.turn);
  stats.turns += live.turn;
}

async function main() {
  for (let g = first; g < first + games; g++) {
    try {
      await runGame(g);
    } catch (error) {
      stats.errors++;
      emit({ id: `${seed}-${g}`, kind: 'driver-error', message: error.stack });
    }
    stats.games++;
  }
  child.stdin.end();
  fs.writeFileSync(path.join(outDir, 'stats.json'), JSON.stringify(stats, null, 1));
  console.log(JSON.stringify(stats));
}

main();
