# Working with the parity comparator

`parity/` plays the same battles in Pokémon Showdown and in the engine and
reports every difference in legal options, outcomes and probabilities. Use it to
see a bug before fixing it, to prove the fix and to prove that nothing else
broke. [parity/README.md](../parity/README.md) is the reference of its commands
and files.

## When to use it

Use it for every change that can reach the doubles mechanics of Champions,
including shared turn or damage code. CI runs the fixed suite on every pull
request; run it locally first.

It only covers doubles of `gen9championsvgc2026regmd`. For singles, another
generation, search or evaluation it proves nothing: use the gates in
[build-and-validation.md](build-and-validation.md). It never replaces the Rust
test that [testing.md](testing.md) asks for.

## Prepare it

Run the commands from the root of the repository, in Git Bash on Windows:

```bash
node parity/src/setup.ts
cargo build --release --locked --manifest-path parity/bridge/Cargo.toml
```

`setup.ts` is needed once for each value of `parity/SHOWDOWN_COMMIT`.

**Build the bridge again after every change of the engine.** The bridge is the
program that contains the engine. The comparator does not know that it is old
and reports the behavior of the previous code without any warning.

The examples use `node parity/src/cli.ts`. The executable `parity/dist/parity`
takes the same options, is faster and uses less memory. Build it with
`node parity/src/build.ts`, and again when `parity/src/` or the Showdown commit
changes. It contains Showdown but not the engine, and needs
`--bridge parity/bridge/target/release/parity-bridge`, with `.exe` on Windows.

## Fix a mechanic

1. **Find its cases.** This lists the signatures of an issue and where they
   appear in the fixed suite; change the number:

   ```bash
   node -e 'const b = JSON.parse(require("fs").readFileSync("parity/baseline.json", "utf8")); for (const [c, s] of Object.entries(b.cases)) for (const n of s) if (b.signatures[n].issue === 371) console.log(c, n)'
   ```

   Without cases, search the baseline for the name of the move, ability or item.
   If it is not there either, [write a battle](#write-a-battle-for-a-mechanic).
2. **Look at one case before changing code:**

   ```bash
   node parity/src/cli.ts reproduce --battles parity/suites/pr.json --case "pr-0115#5"
   ```

   Several signatures can share a case. Work on the one of the issue.
3. **Read the Showdown code** of the mechanic in `parity/.showdown`: `data/` and
   `sim/`, and first `data/mods/champions/`, which overrides them. The report
   says what differs; that code says why.
4. **Fix the engine**, add its Rust test, build the bridge and repeat step 2. The
   signature must disappear.
5. **Run the fixed suite**, with a new `--out` directory each time:

   ```bash
   node parity/src/cli.ts run --battles parity/suites/pr.json --baseline parity/baseline.json --out parity/runs/<name>
   ```

   Read `report.md` and deal with every [new divergence](#new-divergences).
6. **Update the baseline** and include it in the same pull request:

   ```bash
   node parity/src/cli.ts update-baseline --battles parity/suites/pr.json --baseline parity/baseline.json
   ```

   In its diff, check that the signatures and cases that disappear are the ones
   that the change fixes, and write the issue of each signature that appears.

## Read a divergence

A case is `<battle id>#<decision>`, with decisions counted from 0. A signature
names the kind of difference:

| Signature starts with | Meaning |
| --- | --- |
| `options:` | A legal action is missing or extra |
| `outcome:` | A result of Showdown that no branch of the engine has |
| `probability:` | The result exists with another probability |
| `engine-error:`, `engine-panic:`, `engine-crash:`, `engine-timeout:`, `reversal:` | The engine failed or did not restore the state, so the decision was not compared |

The name after the prefix is the most likely cause, not a proof. Confirm it with
the detail that `reproduce` prints:

- `difference`: lists of owner, field, value in Showdown and value in the engine.
  The owner `0:2` is the third Pokémon of the first player.
- `log`: what happened in Showdown in that result.
- `showdown` and `engine`: the complete state texts.
- `state` and `actions`: what the engine received.
- `view`: `average` has no critical hits; `full` has them and divides the damage
  that faints with only some rolls.

## New divergences

Exit code 1 means that something is not in the baseline. For each new signature
or case, reproduce it and decide:

- **The change causes it:** it is a regression. Fix it.
- **It was hidden behind the bug that the change fixes:** confirm that the
  Showdown log involves another mechanic and that the result of the fixed one is
  now correct. Look for its issue, record it in the baseline and name it in the
  pull request. If it has no issue, leave `null` and tell the user.
- **The comparator is wrong:** the engine matches the Showdown code and the report
  still says otherwise. Tell the user, with the case and the evidence, and change
  the comparator only in a separate task, after reading
  [ADR 0002](decisions/0002-parity-comparison-method.md).

Never update the baseline, edit it by hand or change the suite only to make the
check pass.

Exit code 2 is not a result: the comparator failed or the input is wrong. Read
the message and run it again.

## Write a battle for a mechanic

When the fixed suite does not reach a mechanic, write a file with one battle that
does. [The README](../parity/README.md#battles-file) has a complete example and
every rule. Set `decisions` to force the actions that show the bug, and
`maxTurns` to the turn where it appears. Then:

```bash
node parity/src/cli.ts validate --battles <file>
node parity/src/cli.ts run --battles <file> --out parity/runs/<name>
```

Teams must be legal in the format. Without `--baseline`, every divergence is
new, so look for the one of the mechanic. Do not add the battle to
`parity/suites/pr.json`, which is generated.

## Check a change with more battles

The fixed suite is small. For a change in shared code, or with many effects,
compare the engine before and after over other battles. Build the bridge without
the change and run the first two commands; then build it with the change and run
the last one:

```bash
node parity/src/cli.ts generate --out parity/runs/more.json --count 1000 --seed 7 --isolate parity/suites/isolated.json
node parity/src/cli.ts update-baseline --battles parity/runs/more.json --baseline parity/runs/before.json
node parity/src/cli.ts run --battles parity/runs/more.json --baseline parity/runs/before.json --out parity/runs/after
```

What `after` reports as new comes from the change. Always generate with
`--isolate parity/suites/isolated.json`: without it, elements that the engine
rejects are in most battles and almost nothing is compared. Check the percentage
of decisions compared before trusting a run. `parity/runs/` is ignored by Git. `update-baseline` accepts at most 2,000 battles. For more, see
[Large runs](../parity/README.md#large-runs).

## What a passing check does not prove

- The engine still has every divergence of the baseline. Passing means that no
  other one was found.
- Decisions that the engine cannot represent are not compared. The report gives
  the percentage and the reasons.
- A known divergence that gets worse in the same case with the same signature is
  not reported. After touching a mechanic with known divergences, reproduce their
  cases.
- An inconclusive probability check can hide a wrong probability.

In the pull request, say which cases are solved, which new ones were recorded and
why, and the percentage of decisions compared.
