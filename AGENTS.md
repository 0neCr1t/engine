# Working on poke-engine

poke-engine is a Rust battle simulator and search library with a CLI and PyO3 bindings. Work from the active branch. Follow [the doubles mechanics matrix](docs/doubles.md) for implementation scope and sources.

| Path | Responsibility |
| --- | --- |
| `src/lib.rs`, `src/gen1/`, `src/gen2/`, `src/gen3/`, `src/genx/` | Select the generation engine. Genx covers gen4–gen9, Champions and BSS. |
| `src/state.rs`, `src/instruction.rs` | Rosters, active state, codecs, and reversible instruction replay. |
| `src/choices.rs`, `src/genx/state.rs` | Move data, action types, and legal options. |
| `src/genx/generate_instructions.rs` | Turn resolution and move, switch, and residual effects. |
| `src/decision.rs` | Side actions, options, turn resolution and action text for search and CLI (singles and doubles). |
| `src/genx/doubles/` | Doubles options, codec, turn driver (recipients, redirection, guards, queue changes, entries and residual order), VGC preview, focus helpers, ally view and move target categories (`doubles` feature). |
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

## Doubles contracts (v3 — frozen)

The v2 contracts above still apply.

- **Multi-target kernel (v3).** Helpers in `src/state.rs`, all `cfg(feature = "doubles")` and with focus semantics: `Side::partner_index`, `Side::partner` (the live `slot_b` occupant), `State::live_active_positions` (side one slot 0, slot 1, side two slot 0, slot 1) and `State::active_at`. `Choice` gains `spread_hit` (set on each hit of a move with more than one apparent recipient; Champions excludes a commanding Tatsugiri) and `ally_target`. A move with several recipients prepares the actor once (status checks, PP plus Pressure per apparent recipient, `before_move`, charge), hits each recipient in order, and closes once (recoil, drain, Life Orb, `after_move`, pivot).
- **Python build (v3.1).** Singles: `maturin develop --features poke-engine/gen4`, upstream API unchanged. Doubles: `maturin develop --no-default-features --features "champions,doubles"` (any genx feature plus `doubles`, through the features forwarded in `poke-engine-py/Cargo.toml`); `--features poke-engine/doubles` does not enable the Python doubles API. No Python input may panic: errors raise `ValueError`.
- **Persistent doubles effects (v3.2).** The side-conditions field may end with `;d:<side>:<slot 0>[:<slot 1>]`, omitted when every value is 0 (see [State text](docs/doubles.md#state-text)). `<side>` is 13 integers, or 15 when a Lunar Dance is pending (`lunar_dance_0`, `lunar_dance_1` at the end), and `future_strike_source` is 1–12 for Future Sight or 13–24 for Doom Desire. Earlier text stays valid and serializes the same. Occupant data lives in `DamageDealt.occupant_effects` and moves with `SwapSlots`; position, side and battle data live in `Side.doubles_effects`, which `SwapSlots` does not move. `place_position_effect` writes Healing Wish, Lunar Dance and future strikes for the move that ran, its user and its resolved target, so moves called by Sleep Talk, Instruct or Dancer use their own data. `battle_is_over` keeps its values (a gen4 double KO reports -1, as upstream); `State::battle_has_ended()` is true for every terminal state, including the gen4 draw. `battle_is_over() != 0` exactly when `battle_has_ended()`, so search, MCTS and Python treat every final KO, the gen4 draw included, as terminal.
- **Ally view (v3.3).** `State.ally_view_foes: [Abilities; 2]` holds the real foes' effective abilities while `with_ally_pair` runs an ally hit on a same-side view, and is `NONE` elsewhere. It is not serialized, validated or exposed to Python. `neutralizing_gas_active_excluding`, `weather_suppressed`, `any_active_has_ability` and the damage calculation's ability array read it.
- **Dragon Cheer volatiles (v3.4).** `DRAGONCHEER1` (+1 critical-hit stage) and `DRAGONCHEER2` (+2, the ally was Dragon-type when it received the effect) are doubles-only volatiles. An occupant holds at most one of them and `FOCUSENERGY`; `ActiveSlot::validate_common` rejects any other combination, also for Python input (`ValueError`). There is no `DRAGONCHEER` name, and earlier state text stays valid (see [State text](docs/doubles.md#state-text)).
- **Quash markers (v3.5).** The volatile `SAVEDQUASH` marks the slot whose saved action Quash moved last. It exists only during a mid-turn switch request, on at most one slot, and is removed when the turn resumes or the occupant leaves. `State::validate` and `State::try_deserialize` reject it anywhere else. It has no battle effect, and text without it is unchanged (see [State text](docs/doubles.md#state-text)).
- **Transform snapshot (v3.6).** `Pokemon.transform_original` holds the species, types, ability, stats, weight and moves that a transformed Pokémon recovers when it leaves the field, in singles and doubles. Its text form is an optional 30th Pokémon field, `,t:<snapshot>` (see [State text](docs/doubles.md#state-text)), omitted when the Pokémon is not transformed. `Instruction::Transform` stores the previous and the next snapshot, so a second Transform (gen4) keeps the first original and reverses exactly. In singles, read an ability that a transformed Pokémon may not use through `usable_ability` or `focused_abilities`.
- **Timed volatiles (v3.7).** In singles and doubles the volatile-durations field may end with `;t:<disable>:<throat_chop>:<heal_block>:<magnet_rise>:<embargo>:<partial_trap>[:<trap_source>]` (see [State text](docs/doubles.md#state-text)), omitted when every value is 0; the number of `=` fields does not change and older texts stay valid as untimed volatiles. `VolatileStatusDurations.timed` holds the seven values and moves with `SwapSlots`. The parser and `State::validate()` share their ranges. This is a deliberate singles change: the affected options, blocked moves, timer instructions and state text differ from upstream.

### Shared code rules

- **Runtime guard.** Doubles behavior in code shared with singles goes behind `cfg(feature = "doubles")` and, at runtime, `is_doubles_state(state)` (true when either side has `slot_b`). A singles state in a doubles-enabled binary must take exactly the singles path.
- **Damage modifiers.** Doubles damage uses the 4096-based chain in `damage_calc.rs`. Every ability or item damage modifier in `ability_modify_attack_being_used`, `ability_modify_attack_against`, `item_modify_attack_being_used` and `item_modify_attack_against` that the chain also applies sits behind `if !is_doubles`, so it applies once. Add a new modifier to both routes.
- **Champions data.** Champions move data lives in the shared `MOVES` table through `apply_champions_modifiers` in `src/choices.rs` and applies to singles and doubles. Check each entry against `data/mods/champions/moves.ts`. Do not add per-format copies; behavior that differs by format goes behind `is_doubles_state`.
- **Effective abilities and items.** In doubles, read abilities through the suppression-aware helpers (`effective_ability_at`, `effective_ability_focused`) and held items through `doubles_item_active`, so Neutralizing Gas, Klutz, Embargo and Ability Shield are seen from every slot.
- **Terminal states.** The doubles turn driver stops actions and residuals with `battle_has_ended()`; scoring keeps `battle_is_over()`.

### Status

Parts 1 and 2 are complete. The [mechanics matrix](docs/doubles.md) lists each mechanic as `done+tested` with its tests or as `deferred` with its reason, including the remaining approximations.

### Invariants

- Generate each branch from the same canonical input. Applying then reversing a branch must restore the complete state. Balance temporary focus changes on every branch, including misses, faints, and early returns.
- Probability mass per action pair sums to 100 within floating-point tolerance. Preserve legal actions and account for all represented outcomes when coalescing branches.
- New parsers return errors for malformed input and phase-invalid choices. Validate nested fields before indexing or invoking mechanics. Preserve legacy codec behavior for singles.
- Untrusted state text enters through `State::try_deserialize`. Code that builds a doubles `State` directly must call `State::validate()` first: the turn driver does not re-validate on the search hot path.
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
$pokeBuilds = @(
    @{ Args = @('--features', 'poke-engine/gen4'); ExpectDoubles = '0' },
    @{ Args = @('--no-default-features', '--features', 'champions,doubles'); ExpectDoubles = '1' }
)
try {
    foreach ($pokeBuild in $pokeBuilds) {
        Push-Location poke-engine-py
        try {
            & $pokeMaturin develop @($pokeBuild.Args)
            if ($LASTEXITCODE -ne 0) { throw 'maturin develop failed' }
        } finally {
            Pop-Location
        }
        $env:POKE_ENGINE_EXPECT_DOUBLES = $pokeBuild.ExpectDoubles
        & $pokePython -m pytest -p no:cacheprovider --rootdir=poke-engine-py/python poke-engine-py/python/tests
        if ($LASTEXITCODE -ne 0) { throw 'pytest failed' }
    }
    foreach ($pokeExample in @('doubles_mcts.py', 'doubles_selfplay.py')) {
        & $pokePython (Join-Path 'poke-engine-py/examples' $pokeExample)
        if ($LASTEXITCODE -ne 0) { throw "example $pokeExample failed" }
    }
    & $pokePython -m ruff format --check poke-engine-py
    if ($LASTEXITCODE -ne 0) { throw 'ruff format --check failed' }
} finally {
    Remove-Item Env:POKE_ENGINE_EXPECT_DOUBLES -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath $pokePackageDir -Filter 'poke_engine*.pyd' -File |
        Where-Object { $_.FullName -notin $pokeExistingPyd } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName }
}
```

The singles build skips `test_doubles.py`. With `POKE_ENGINE_EXPECT_DOUBLES=1` those tests run even if the build silently lacks doubles, so a broken doubles build fails instead of skipping. The doubles examples need the doubles build, which is the last one installed.
