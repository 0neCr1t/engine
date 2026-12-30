# Parity harness seed

Starting material for the Showdown parity comparator. It comes from the audit of commit `3123c11` against Pokémon Showdown `7aa073f`. It is working audit code, not the final module: reuse what helps and delete this folder when the comparator replaces it.

## What it does

`traj.js` plays random Champions doubles games in Showdown. At every decision it compares the legal options of both simulators, then checks that each sampled Showdown outcome is one of the branches the engine returns. After a match the engine continues from its own state. After a divergence it reloads the state converted from Showdown.

| File | Role |
| --- | --- |
| `traj.js` | Driver: games, decisions, comparison and `events.jsonl` output |
| `sum.js`, `tri.js` | Summaries of a run |
| `noise.txt` | Moves and items with frequent known bugs, for `--exclude` |
| `lib/convert.js` | Showdown battle to engine state text |
| `lib/convert-single-turn.js` | Later variant of the same converter, used to compare isolated turns |
| `lib/parse.js`, `lib/match.js` | State text parser, comparison and tolerances |
| `lib/play.js` | Legal options, snapshot restore and the patches that make Showdown use average damage and three hits |
| `lib/teams.js`, `lib/rng.js` | Seeded random legal teams |
| `lib/known.js`, `lib/tokens.js` | Labels for causes known when the harness was written |
| `bridge/` | Rust process that exposes the engine over standard input and output |

## Run

Clone Pokémon Showdown at `7aa073fb2e466ad984fa24619312f87e42543a46`, run `node build` in it and set `SD_ROOT` to its path. Then, from this folder:

```sh
(cd bridge && cargo build --release --features champions)
node traj.js --games=20 --seed=21 --exclude=noise.txt --out=runs/smoke
node sum.js runs/smoke
```

`HARNESS` overrides the path of the bridge executable. On commit `3123c11` this run gives 320 steps, 492 outcomes, 454 matches, 38 divergences and no errors.

## Known limits

- The game path depends on the engine: after a match, `traj.js` continues from the sample that matched. A regression set needs a path that depends only on its input.
- It checks that an outcome exists among the branches, not that its probability is right.
- Damage is compared with tolerances, using the average roll.
- `convert-single-turn.js` differs from `convert.js` in two-turn moves, the last move target, Baton Pass, pending residuals and the Syrup Bomb counter. Which one is right has to be settled for each case.
- `known.js` uses the internal labels of the audit, not issue numbers.
