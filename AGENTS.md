# Working on poke-engine

poke-engine is a Rust battle simulator and search library with a CLI and PyO3 bindings. Work from the active branch. Follow [the doubles mechanics matrix](docs/doubles.md) for implementation scope and sources.

| Path | Responsibility |
| --- | --- |
| `src/lib.rs`, `src/gen1/`, `src/gen2/`, `src/gen3/`, `src/genx/` | Select the generation engine. Genx covers gen4–gen9, Champions and BSS. |
| `src/state.rs`, `src/instruction.rs` | Rosters, active state, codecs, and reversible instruction replay. |
| `src/choices.rs`, `src/genx/state.rs` | Move data, action types, and legal options. |
| `src/genx/generate_instructions.rs` | Turn resolution and move, switch, and residual effects. |
| `src/decision.rs` | Side actions, options, turn resolution and action text for search and CLI (singles and doubles). |
| `src/genx/doubles/` | Doubles options, codec, turn driver, VGC preview, ally targets and move target categories (`doubles` feature). |
| `src/search.rs`, `src/mcts.rs`, `src/mcts_threaded.rs` | Expectiminimax and both MCTS implementations. |
| `src/io.rs`, `src/main.rs`, `data/benchmark.rs` | CLI, REPL, and benchmark. |
| `poke-engine-py/` | PyO3 extension, Python API, type stubs, and tests. |

## Singles compatibility

Singles must stay identical bit for bit, including instructions and order, probability bits, serialized state, and CLI output. Every doubles-only type, field, variant, and branch lives behind `cfg(feature = "doubles")`. The singles golden corpus must produce an empty diff, including for legacy singles inputs in doubles-enabled binaries. Any build with `doubles` and gen1, gen2, or gen3 must fail at `compile_error!`.

## Doubles contracts (v2 — frozen)

- **Focus.** The existing per-active fields of `Side`, plus `side_conditions.protect` and `side_conditions.toxic_count`, describe the focused slot. `slot_b: Option<ActiveSlot>` holds the other slot (`None` = no second slot) and `saved_move_target` the focused slot's saved target. Canonical form is slot 0 in focus on both sides: required between turns, at decisions, when serializing and on every returned branch. `Side::swap_slots` and `Instruction::SwapSlots(SideReference)` exchange the per-active fields with `slot_b`; a swap is its own inverse and a no-op without `slot_b`. `ActiveSlot`'s field list is declared once in `src/state.rs` and drives the swap, the codec and `Default`.
- **Focus protocol.** Singles helpers read state before applying `incoming_instructions`. So: apply `prefix` (branch instructions so far plus the `SwapSlots` that focus actor and target, see `State::focus_instructions`), call the singles helper with `StateInstructions::default()`, reverse `prefix`, and return each branch as `prefix ++ branch ++ unswaps` with `percentage = prefix% * branch% / 100`. Every branch ends canonical, including misses, faints and early returns.
- **Helpers** (`src/state.rs`): `BattlePosition { side, slot }`, `Side::{active_index_of, slot_present, slot_alive, bench_indices, has_alive_reserve}`, `State::focus_instructions`. A present slot whose occupant has fainted and has no bench to replace it is empty: it does not act and cannot be targeted. `has_alive_reserve` equals `visible_alive_pkmn() > 1` without `slot_b`.
- **Decision layer** (`src/decision.rs`, all generations): `SideAction` (`MoveChoice` in singles, `[SlotChoice; 2]` with `doubles`), `get_all_side_options`, `root_get_all_side_options`, `generate_instructions_from_side_actions`, `side_action_to_string`, `side_action_from_string`, `is_none_action`. Search and CLI use only this layer. Singles functions are `#[inline]` wrappers over the existing ones. **Legacy route:** with `doubles`, when neither side has `slot_b` the layer wraps the singles path (`[SlotChoice { c, None }, SlotChoice::NONE]`), so the singles golden corpus is byte-identical in doubles-enabled binaries. Otherwise it calls `crate::engine::doubles::{options, codec, turn}`. Text for a side without `slot_b` is singles text.
- **Action text.** Slot: `none` | `switch <pokemon>` | `<move>[-mega|-tera][,<t>]`. `t` is `0`/`1` for a foe slot and `-1`/`-2` for own slot 0/1 (Showdown style), printed only when the move's target category requires one. Side: `<slot0>;<slot1>`. Preview (`MoveChoice::TeamPreviewDoubles`): `<lead0>,<lead1>,<reserve0>,<reserve1>`. Parsers return `Err`, never panic.
- **State text.** See [State text](docs/doubles.md#state-text): 29 `=` fields per side without `slot_b`, 55 with it. Load doubles states with `State::try_deserialize`; the legacy `State::deserialize` is unchanged and ignores the suffix.

### Open for part 2

Spread moves and multi-target effects, redirection, guards, ally-specific move effects and the ally-target move prologue, real speed order between slots in end-of-turn pass B, grouped entry hooks, Intimidate on both foes and Trace's target set, Quick Claw and full Custap ordering, newly-switched target context (Fishious Rend, Upper Hand), Pursuit interception of pivots and its guaranteed hit, position-scoped Wish/Future Sight/Leech Seed, final double KO rules, the Pain Split `hp > maxhp` clamp, the PyO3 binding with `doubles`, and the `integration-api` adaptation to `-1`/`-2` targets. See the [mechanics matrix](docs/doubles.md).

### Invariants

- Generate each branch from the same canonical input. Applying then reversing a branch must restore the complete state. Balance temporary focus changes on every branch, including misses, faints, and early returns.
- Probability mass per action pair sums to 100 within floating-point tolerance. Preserve legal actions and account for all represented outcomes when coalescing branches.
- New parsers return errors for malformed input and phase-invalid choices. Validate nested fields before indexing or invoking mechanics. Preserve legacy codec behavior for singles.
- Untrusted state text enters through `State::try_deserialize`. Code that builds a doubles `State` directly must call `State::validate()` first: the turn driver does not re-validate on the search hot path, because the engine itself can reach states outside the bounds (Pain Split).
- Bound joint actions by the per-slot product before pruning: 28 options per slot and 784 per side (40 and 1600 if a format exposed Mega and Tera together). A four-actor move phase has at most 24 actor orders.

## Conventions

Use the engine's generation-gated constants and helpers. Put integration tests in `tests/*.rs` with a file-level `#![cfg(...)]` as needed. Assert exact instructions and round-trip the internal state with apply and reverse. Keep changes local, avoid reformatting files owned by another worker, and add no dependencies. Use `feat:` and `fix:` commit subjects.

## Windows verification

Run from the repository root. Set `$pokeScratch` to your assigned absolute scratch directory. During parallel work use only your own artifacts and follow the execution's verification scope.

### Rust gates (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$modernPokeFeatures = @('gen4','gen5','gen6','gen7','gen8','gen9','terastallization','champions','bss')
foreach ($pokeFeature in (@('gen1','gen2','gen3') + $modernPokeFeatures)) {
    cargo test -p poke-engine --no-default-features --features $pokeFeature
    if ($LASTEXITCODE -ne 0) { throw "Singles gate failed for $pokeFeature" }
}
foreach ($pokeFeature in $modernPokeFeatures) {
    cargo test -p poke-engine --no-default-features --features "$pokeFeature,doubles"
    if ($LASTEXITCODE -ne 0) { throw "Doubles gate failed for $pokeFeature" }
}
foreach ($pokeFeature in @('gen1','gen2','gen3')) {
    $pokeDiagnostic = cargo check -p poke-engine --no-default-features --features "$pokeFeature,doubles" 2>&1
    if ($LASTEXITCODE -eq 0 -or ($pokeDiagnostic -join "`n") -notmatch 'only supported for gen4\+') {
        throw "Missing doubles compile_error! for $pokeFeature"
    }
}
cargo fmt -- --check
```

### Golden corpus (Git Bash from PowerShell)

```powershell
$pokeBash = 'C:\Program Files\Git\bin\bash.exe'
$pokeRepo = (Get-Location).Path
& $pokeBash ../.docs/doubles/golden/run_golden.sh $pokeRepo "$pokeScratch/golden-target" "$pokeScratch/golden-actual"
if ($LASTEXITCODE -ne 0) { throw 'Singles golden run failed' }
& $pokeBash ../.docs/doubles/golden/compare.sh "$pokeScratch/golden-actual"
if ($LASTEXITCODE -ne 0) { throw 'Singles golden differs' }
& $pokeBash ../.docs/doubles/golden/run_golden.sh $pokeRepo "$pokeScratch/golden-target" "$pokeScratch/golden-doubles" doubles
if ($LASTEXITCODE -ne 0) { throw 'Doubles-enabled golden run failed' }
& $pokeBash ../.docs/doubles/golden/compare.sh "$pokeScratch/golden-doubles"
if ($LASTEXITCODE -ne 0) { throw 'Doubles-enabled golden differs' }
```

### Benchmark (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$pokeFixture = Join-Path $pokeScratch 'gen9randombattle-lf.txt'
$pokeRows = Get-Content -LiteralPath data/gen9randombattle.txt
[IO.File]::WriteAllText($pokeFixture, ($pokeRows -join "`n"), [Text.UTF8Encoding]::new($false))
cargo run -p poke-engine --release --no-default-features --features gen9 --bin benchmark -- --file-name "$pokeFixture" --iterations 250000 --threads 1
```

### Python bindings (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = Join-Path $pokeScratch 'cargo-target'
$pokeVenv = Join-Path $pokeScratch 'venv'
py -3.13 -m venv $pokeVenv
$env:VIRTUAL_ENV = $pokeVenv
$pokePython = Join-Path $pokeVenv 'Scripts/python.exe'
$pokeMaturin = Join-Path $pokeVenv 'Scripts/maturin.exe'
& $pokePython -m pip install -r poke-engine-py/requirements.txt -r poke-engine-py/requirements-dev.txt
$pokePackageDir = Resolve-Path -LiteralPath poke-engine-py/python/poke_engine
$pokeExistingPyd = @(Get-ChildItem -LiteralPath $pokePackageDir -Filter 'poke_engine*.pyd' -File |
    Select-Object -ExpandProperty FullName)
try {
    Push-Location poke-engine-py
    try {
        & $pokeMaturin develop --features 'poke-engine/gen4'
        if ($LASTEXITCODE -ne 0) { throw 'maturin develop failed' }
    } finally {
        Pop-Location
    }
    & $pokePython -m pytest -p no:cacheprovider --rootdir=poke-engine-py/python poke-engine-py/python/tests
    if ($LASTEXITCODE -ne 0) { throw 'pytest failed' }
    & $pokePython -m ruff format --check poke-engine-py
    if ($LASTEXITCODE -ne 0) { throw 'ruff format --check failed' }
} finally {
    Get-ChildItem -LiteralPath $pokePackageDir -Filter 'poke_engine*.pyd' -File |
        Where-Object { $_.FullName -notin $pokeExistingPyd } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName }
}
```

The binding does not build with `doubles` yet (it constructs `Side` without the doubles fields); that gate arrives with the part 2 binding.
