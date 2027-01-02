# Showdown parity comparator

This module plays the same battles in Pokémon Showdown and in the engine and
reports where they differ. Showdown is the reference, even where it differs from
the original game. It answers three questions:

- Does a fix correct what it says without breaking another mechanic?
- How close is the engine to Showdown over a large number of battles?
- What changes for the engine when Showdown changes?

The battles come from a JSON file. Showdown alone decides how they go, so their
path depends only on that file, the Showdown commit and the comparator's choice
rules, never on the engine or on the leaf budget.
At each decision the state of Showdown is converted to engine state text, and the
legal options, the outcomes and their probabilities are compared.
[ADR 0002](../.agents/decisions/0002-parity-comparison-method.md) explains the
method, its tolerances and its limits.
[ADR 0001](../.agents/decisions/0001-compiled-showdown-runtime.md) explains why
the comparator is delivered as an executable compiled with Bun.

It only covers doubles of `gen9championsvgc2026regmd`; see
[Add another format](#add-another-format). To fix a mechanic of the engine with it,
step by step, read [.agents/parity.md](../.agents/parity.md).

## Requirements

- Node 22.18 or later, Git and npm, to prepare Showdown.
- Rust, to build the engine bridge.
- Bun at the version of [BUN_VERSION](BUN_VERSION), only to build the executable.

## Quick start

From the root of the repository:

```bash
node parity/src/setup.ts
cargo build --release --locked --manifest-path parity/bridge/Cargo.toml
node parity/src/cli.ts generate --out battles.json --count 100 --seed 1 --isolate parity/suites/isolated.json
node parity/src/cli.ts run --battles battles.json --out parity/runs/first
```

`setup.ts` prepares the commit of [SHOWDOWN_COMMIT](SHOWDOWN_COMMIT) in
`parity/.showdown`. The last command writes `report.md` and `report.json` in
`parity/runs/first`.

The same commands work with `bun parity/src/cli.ts`. For large runs, build the
executable, which uses about half the memory of Node per process:

```bash
node parity/src/build.ts
parity/dist/parity run --battles battles.json --out parity/runs/second --bridge <bridge>
```

It contains Showdown and can be moved to another folder. It has no default
bridge, so it needs `--bridge` or `PARITY_BRIDGE`. The reports of Node, Bun and
the executable are identical.

## Commands

`--help` lists every option.

| Command | What it does |
| --- | --- |
| `generate` | Writes a battles file with legal teams that cover the moves, items and abilities of the format |
| `validate` | Checks a battles file and the legality of its teams, and lists every problem of the teams |
| `run` | Compares the battles of a file and writes the report |
| `report` | Merges the runs of several shards into one report |
| `reproduce` | Compares one decision again and prints its detail as JSON |
| `update-baseline` | Runs the fixed suite and writes its divergences to the baseline |

| Environment variable | Meaning | Default |
| --- | --- | --- |
| `SHOWDOWN_ROOT` | Showdown checkout; the executable ignores it | `parity/.showdown` |
| `PARITY_BRIDGE` | Engine bridge, when there is no `--bridge` | `parity/bridge/target/release/parity-bridge` |

### Generate battles

```bash
node parity/src/cli.ts generate --out battles.json --count 100 --seed 1
```

| Option | Meaning |
| --- | --- |
| `--out <file>` | Battles file to write |
| `--count <n>` | Number of battles |
| `--seed <integer>` | Seed of the teams and of the battles |
| `--format <id>` | Showdown format, `gen9championsvgc2026regmd` by default |
| `--id-prefix <prefix>` | Start of every id, `battle` by default |
| `--max-turns <n>` | `maxTurns` of every battle |
| `--coverage <file>` | Report of what the teams cover, and the reason for what they do not |
| `--isolate <file>` | List of items, abilities and moves that appear only in a battle of their own |

The same options and Showdown commit give the same file. With the other options
equal, the battles of a shorter file are the first ones of a longer file. The
coverage says which moves, items and abilities are present in a team. It does not
say that a battle uses them.

`--isolate` is for elements that the engine does not define. One of them in
either team makes the engine reject the state, so the decisions of that battle
cannot be compared. Use it with
[suites/isolated.json](suites/isolated.json) for every suite that is going to be
compared: without it most battles have one. The file has the names as Showdown
writes them, and every key is optional:

```json
{"items": ["Light Clay"], "abilities": ["Special Order"], "moves": []}
```

- Each listed element has one short battle, and no other battle contains it. A
  Mega Stone is also left out of the other battles when its Mega Evolution has a
  listed ability.
- These battles come first and are part of `--count`, which cannot be smaller
  than the list.
- Their `maxTurns` is 1. It is 2 for an ability that comes from a Mega Evolution:
  `decisions` makes it evolve in the first turn, and the second one shows the
  ability to the engine.
- In the coverage, the other elements of these battles do not count as present.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Nothing new |
| 1 | New divergences; in `reproduce`, the divergence is present |
| 2 | Comparator error, input error, missing battles or interrupted run. It wins over 1 |

An engine error, panic, crash or timeout is a divergence. A Showdown exception, a
rejected decision, an illegal team or a state that cannot be converted is a
comparator error: it is counted apart, and the other battles go on.

## Battles file

Example with every field:

```json
{
  "schemaVersion": 1,
  "battles": [
    {
      "id": "example-1",
      "format": "gen9championsvgc2026regmd",
      "seed": "1,2,3,4",
      "maxTurns": 5,
      "teams": [
        [
          {"name": "Incineroar", "species": "Incineroar", "ability": "Intimidate", "item": "Sitrus Berry", "moves": ["Fake Out", "Flare Blitz", "Parting Shot", "Protect"], "nature": "Adamant", "evs": {"hp": 32, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"},
          {"name": "Garchomp", "species": "Garchomp", "ability": "Rough Skin", "item": "Focus Sash", "moves": ["Earthquake", "Dragon Claw", "Protect"], "nature": "Jolly", "evs": {"hp": 0, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Whimsicott", "species": "Whimsicott", "ability": "Prankster", "item": "Leftovers", "moves": ["Tailwind", "Moonblast", "Protect"], "nature": "Timid", "evs": {"hp": 0, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Gengar", "species": "Gengar", "ability": "Cursed Body", "item": "Choice Scarf", "moves": ["Shadow Ball", "Sludge Bomb"], "nature": "Modest", "evs": {"hp": 0, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"},
          {"name": "Sylveon", "species": "Sylveon", "ability": "Pixilate", "item": "Fairy Feather", "moves": ["Hyper Voice", "Protect"], "nature": "Modest", "evs": {"hp": 32, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Tyranitar", "species": "Tyranitar", "ability": "Sand Stream", "item": "Lum Berry", "moves": ["Rock Slide", "Crunch", "Protect"], "nature": "Adamant", "evs": {"hp": 32, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"}
        ],
        [
          {"name": "Tyranitar", "species": "Tyranitar", "ability": "Sand Stream", "item": "Lum Berry", "moves": ["Rock Slide", "Crunch", "Protect"], "nature": "Adamant", "evs": {"hp": 32, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"},
          {"name": "Sylveon", "species": "Sylveon", "ability": "Pixilate", "item": "Fairy Feather", "moves": ["Hyper Voice", "Protect"], "nature": "Modest", "evs": {"hp": 32, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Gengar", "species": "Gengar", "ability": "Cursed Body", "item": "Choice Scarf", "moves": ["Shadow Ball", "Sludge Bomb"], "nature": "Modest", "evs": {"hp": 0, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"},
          {"name": "Whimsicott", "species": "Whimsicott", "ability": "Prankster", "item": "Leftovers", "moves": ["Tailwind", "Moonblast", "Protect"], "nature": "Timid", "evs": {"hp": 0, "atk": 0, "def": 0, "spa": 32, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Garchomp", "species": "Garchomp", "ability": "Rough Skin", "item": "Focus Sash", "moves": ["Earthquake", "Dragon Claw", "Protect"], "nature": "Jolly", "evs": {"hp": 0, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 32}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "F"},
          {"name": "Incineroar", "species": "Incineroar", "ability": "Intimidate", "item": "Sitrus Berry", "moves": ["Fake Out", "Flare Blitz", "Parting Shot", "Protect"], "nature": "Adamant", "evs": {"hp": 32, "atk": 32, "def": 0, "spa": 0, "spd": 0, "spe": 0}, "ivs": {"hp": 31, "atk": 31, "def": 31, "spa": 31, "spd": 31, "spe": 31}, "level": 50, "gender": "M"}
        ]
      ],
      "decisions": [
        ["team 1234", "team 6543"],
        ["move 1 1, move 1", "move 1 1, move 1"]
      ]
    }
  ]
}
```

| Field | Rule |
| --- | --- |
| `schemaVersion` | `1` |
| `battles` | 1 to 1,000,000 battles |
| `id` | 1 to 64 letters, digits, `.`, `_` or `-`; unique in the file |
| `format` | Id of a Showdown format |
| `seed` | Four integers from 0 to 65535 separated by commas |
| `maxTurns` | Optional, 1 to 100, 12 by default |
| `teams` | Two teams of 1 to 6 Pokémon, legal for the format according to Showdown's TeamValidator |
| `decisions` | Optional, at most 1,000 pairs, one for each decision point |

- Every field of a Pokémon is required. `item` can be empty, `gender` is `M`, `F`
  or `N`, a team has no repeated `name`, and `evs` and `ivs` have the six stats.
- `evs` has the values that the format uses. In Champions they are its stat
  points.
- A decision is a pair of choices in Showdown syntax, or `null` for a player that
  has nothing to decide. When the list ends, the seed chooses.
- Unknown keys are errors. A message names the battle and the field, for example
  `battle "example-1": teams[0][1].level: must be an integer between 1 and 100`.

## Reports

Both files depend only on the battles, the leaf budget, the baseline and the
commits of Showdown and the engine. The number of processes, shards or resumes
does not change a byte.

- `report.md` is the summary: totals, comparator errors, and the count and first
  five cases of each signature.
- `report.json` also has, for each signature, the first 1,000 cases in suite
  order, the number omitted, and a complete example: the battle with its
  decisions up to that point and the detail of the difference. With more than
  1,000 new or known signatures, only the 1,000 that appear first in the suite
  keep the detail; `reproduce` prints it for the others. The omitted cases are in
  the `results.jsonl` of each run, with one line for each battle.

Read first how much was compared. The engine can reject a state, panic, crash,
not answer in time or not restore the state, and some state of Showdown has no
place in it (`engine-error: state: <element> is not represented`, with the
differences that it replaces in `detail.instead`). That decision then counts as
not compared, even if only one of its two views failed, and its real differences
stay hidden. The summary of `run` and both reports give the decisions compared,
those not compared and the percentage compared, rounded down. `report.md` also
lists the failures, with the number of decisions of each one. These figures do
not change the exit code, so a run with known failures only can exit with 0 after
comparing very little. A decision that a comparator error stopped is in neither
count.

A **signature** names a kind of difference without the data of one battle. A
**case** is `<battle id>#<decision>`, with decisions counted from 0. A signature
counts once for each case.

Comparator errors start with the case followed by `: `. Pass the case to
`reproduce --case`. Errors without a decision start with the battle ID instead.

| Section | Contents |
| --- | --- |
| `new` | Divergences that the baseline does not have |
| `known` | Divergences of the baseline |
| `resolved` | Cases of the baseline that no longer appear in a decision that was compared and whose probability check was conclusive. They are a notice, not a failure |

`pathDigest` identifies the path of all the battles and includes the converted
state text. It must be the same for two versions of the engine with the same
battles, Showdown commit, comparator choice rules and state conversion.

`--leaf-budget` limits the outcomes explored for each decision. A smaller budget
is faster and leaves more probability unexplored, so it can miss rare outcomes
and make more probability checks inconclusive. The report gives both figures. Use
the default with the fixed suite: another value can show cases as new or resolved.

### Reproduce a divergence

The report is enough. A case of the battles file also works:

```bash
node parity/src/cli.ts reproduce --report report.json --signature "<signature>"
node parity/src/cli.ts reproduce --battles battles.json --case battle-0015#3
```

A decision that the battle does not have gives exit code 2 and the valid range.

## Baseline

[baseline.json](baseline.json) lists the known divergences: each signature, with
its issue and an optional note, and the cases of the fixed suite,
[suites/pr.json](suites/pr.json).

- In any other suite, a divergence is known when its signature is in the
  baseline.
- In the fixed suite, its case must also be listed.
- `run` and `report` refuse a baseline of another Showdown commit. Without
  `--baseline`, every divergence is new.

Check a change of the engine against it:

```bash
node parity/src/cli.ts run --battles parity/suites/pr.json --baseline parity/baseline.json --out parity/runs/pr
```

After a fix, update it in the same pull request:

```bash
node parity/src/cli.ts update-baseline --battles parity/suites/pr.json --baseline parity/baseline.json
```

- The update keeps the issue and the note of the signatures that remain. Write
  them by hand in the file for the new ones.
- It removes a signature when the same suite listed it and no longer shows it.
  Signatures that came from other runs stay; delete them by hand.
- `--report <report.json>` adds the signatures of a larger run. Pass it again if
  the signature was removed but still appears there.
- A battle with a comparator error keeps its previous cases, and the exit code
  is 2. A decision that the engine did not let compare also keeps its case.
- The fixed suite can have at most 2,000 battles.

This command generates the fixed suite:

```bash
node parity/src/cli.ts generate --out parity/suites/pr.json --count 219 --seed 1 --id-prefix pr --isolate parity/suites/isolated.json
```

It has one battle for each element of [suites/isolated.json](suites/isolated.json),
the legal items, abilities and moves that the engine rejects, and then 200 normal
battles. `generate` does not ask the engine, so the list is kept by hand:

- When the engine adds an element, remove its name. `generate.test.ts` prints the
  names that the bridge already accepts, and fails when it accepts all of them.
- When a report has an `engine-error` with `state: invalid` and an element that
  is not in the list, add its name.

After changing the list, generate the suite again with `--count` equal to 200
plus the length of the list.

Its hash covers the content of the battles, not line endings or indentation. A
suite with other battles has another hash, and then the cases of the baseline no
longer apply: run `update-baseline` in the same change. A test fails while the
baseline has the hash of another suite or another commit than `SHOWDOWN_COMMIT`.

## Large runs

One battles file can hold a million battles, about 3.8 GB. The file is read in
pieces, so it can have any size and any JSON layout:

```bash
node parity/src/cli.ts generate --out million.json --count 1000000 --seed 1 --isolate parity/suites/isolated.json
node parity/src/cli.ts run --battles million.json --out parity/runs/million --baseline parity/baseline.json
```

`run` checks the whole file before it compares the first battle. It takes about a
minute for a million battles. The processes check the legality of each team
before they compare its battle. `validate` checks both things without comparing
anything, but in one process: about 40 minutes for a million battles. Do not
change the file until the run ends.

Several files with a different `--seed` and `--id-prefix`, each with its own run
and report, are an alternative. `report` merges the shards of one file, not runs
of different files.

- **Processes.** `run` uses all the processors, limited by the free memory, and
  counts 420 MiB for each process and its bridge. The measured peak is about
  410 MB in Node and 210 MB in the executable. `--jobs` sets another number.
- **Memory.** The coordinator does not keep the battles or the results, only a
  small amount for each battle: about 250 MB for a million battles. Writing the
  report comes later, when the other processes have ended, and its memory depends
  on the number of signatures: about 1.3 GB in a synthetic run with 35,000.
- **Shards.** `--shard 2/4` runs the second of four parts. Every part needs the
  same battles file, bridge binary, Showdown commit, comparator sources and leaf
  budget. Merge them with:

  ```bash
  node parity/src/cli.ts report --out merged part-1 part-2 part-3 part-4
  ```

  Different, repeated or missing parts give exit code 2.
- **Resume.** Each finished battle is a line of `results.jsonl`. After Ctrl+C, a
  crash or a kill, repeat the command with `--resume`. An unfinished last line is
  discarded and its battle runs again. Another suite, commit, bridge,
  budget, shard or version of the comparator sources is refused.
- **Dead processes.** If a process dies, its battle is tried once more in a new
  one. A second death is a comparator error of that battle.
- **Disk.** A battle takes about 70 KB of `results.jsonl`. In suites of more than
  2,000 battles, each process stores the detail and the battle only the first
  time that it sees a signature. Every case is still stored, but the detail of a
  repeated one needs `reproduce --battles <file> --case <case>`. A battle then
  takes about 2.6 KB plus those first details, so a million battles need about
  5 GB.

## Update Showdown by hand

1. Write the new commit in `SHOWDOWN_COMMIT` and run `node parity/src/setup.ts`.
2. Run `validate` with `suites/pr.json`. If a team is no longer legal, generate
   the suite again.
3. Run `update-baseline` and review the changes of `baseline.json`.
4. If you use the executable, build it again.

## Automatic Showdown update

The workflow [parity-showdown-update.yml](../.github/workflows/parity-showdown-update.yml)
runs every Monday and can also be started by hand from the Actions tab. It opens
or updates one pull request, from the branch `automation/parity-showdown-update`,
with the new `SHOWDOWN_COMMIT`, the updated `baseline.json` and a report. It
never merges and never opens issues.

It looks for the latest commit of Showdown's default branch that changes one of
these paths:

- `sim/`, `lib/`, `data/` and `config/formats.ts`: the simulator loads its code,
  its data and the list of formats from them.
- `build`, `tools/build-utils.js`, `tsconfig.json`, `package.json` and
  `package-lock.json`: they decide what the build produces.

`data/text/` (descriptions) and `data/random-battles/` (random teams) do not
count, because a battle with given teams loads neither. The other mods in
`data/mods/` do count, although a format uses few of them: a run without
differences is cheaper than a missed change.

Both commits run the fixed suite against the same engine, so every difference in
the report comes from Showdown. Battles that are no longer legal are left out of
both runs and listed. In that case, regenerate `suites/pr.json` and the baseline
before merging.

### Before merging

- Close and reopen the pull request to run CI on it. GitHub does not start other
  workflows for a pull request created with `GITHUB_TOKEN`.
- Each run replaces the content of the branch. Merge it, or move your changes to
  another branch, before the next run.
- The executable for Linux x64 is an artifact of the workflow run. It contains a
  Showdown commit that nobody has reviewed until the pull request is merged, so
  treat it as untrusted code before that. After extracting it, restore its
  permission with `chmod +x parity`.

The repository must allow Actions to create pull requests: Settings > Actions >
General > Workflow permissions > "Allow GitHub Actions to create and approve pull
requests". Without it the workflow pushes the branch and fails with a message that
names the setting. Enable it and start a new run. Retrying an old one is refused
when `parity/`, `src/` or `Cargo.toml` have changed in `main` since then, or when the branch
already has a newer Showdown commit.

The job that runs the new Showdown commit has no write permission and does not
write the report of the job summary: the job that publishes does, after making its
Markdown harmless. The comparison also hides the control variables of Actions from
the processes that run Showdown. That is an extra precaution, not a barrier: code
in the same job can find those files by other means.

### Run it locally

Build the bridge first. `--out` must not exist.

```bash
node parity/src/update-showdown.ts check
node parity/src/update-showdown.ts compare --commit <sha> --work <directory> --out <new directory>
node parity/src/update-showdown.ts publish --commit <sha> --input <new directory> --repository <owner>/<name> --dry-run
```

`check` prints `candidate=<sha>`, or `candidate=` when there is nothing new.
`publish --dry-run` validates the directory and prints the pull request without
publishing anything. It does not check `main` or the branch, which only matter when
it publishes. It needs `gh` with a session.

## Add another format

`format` is a parameter of the battles, but the comparator is only checked with
`gen9championsvgc2026regmd`. Another format needs:

1. A feature in [bridge/Cargo.toml](bridge/Cargo.toml) with the engine features of
   its generation, and a bridge built with it.
2. A review of the state conversion and of the random calls of its Showdown mod,
   as ADR 0002 describes.
3. Battles made with `generate --format <id>`, and their own suite and baseline.

## Tests

They need the checkout of `setup.ts`, the bridge and, for the build, Bun:

```bash
node --test "parity/test/*.test.ts"
bun test --timeout 60000 ./parity/test
```
