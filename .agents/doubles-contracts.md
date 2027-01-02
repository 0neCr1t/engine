# Doubles contracts

These contracts are frozen. [general.md](general.md#scope-of-a-change) says what to
do when a task needs to change one.

## Allowed changes

State text and action text may grow without asking the user, only with optional
fields that are omitted when they hold their default value. Every earlier text
must still be read and written the same. The same pull request updates:

- the codec, and the Python API if it exposes the field;
- the documentation of the text and this contract;
- the conversion in `parity/src/` if the comparator needs the field, and nothing
  else of the comparator.

Gen2 and gen3 singles state text has an optional `/eot` field for a pending
end of turn. See [State text format](../docs/state-format.md#state).

Gen1 state text has an optional `;p:<slot>:<uses>:<damage>` part at the end of
the volatile durations. See
[Partial trap lock](../docs/state-format.md#partial-trap-lock).

From gen3, singles state text uses the optional `;attempted` suffix on
`move:none` for an occupant whose first move attempt ended in flinch. See
[Side](../docs/state-format.md#side).

## Doubles contracts (v2 — frozen)

- **Focus.** The existing per-active fields of `Side`, plus `side_conditions.protect` and `side_conditions.toxic_count`, describe the focused slot. `slot_b: Option<ActiveSlot>` holds the other slot (`None` = no second slot) and `saved_move_target` the focused slot's saved target. Canonical form is slot 0 in focus on both sides: required between turns, at decisions, when serializing and on every returned branch. `Side::swap_slots` and `Instruction::SwapSlots(SideReference)` exchange the per-active fields with `slot_b`; a swap is its own inverse and a no-op without `slot_b`. `ActiveSlot`'s field list is declared once in `src/state.rs` and drives the swap, the codec and `Default`.
- **Focus protocol.** Singles helpers read state before applying `incoming_instructions`. So: apply `prefix` (branch instructions so far plus the `SwapSlots` that focus actor and target, see `State::focus_instructions`), call the singles helper with `StateInstructions::default()`, reverse `prefix`, and return each branch as `prefix ++ branch ++ unswaps` with `percentage = prefix% * branch% / 100`. Every branch ends canonical, including misses, faints and early returns.
- **Helpers** (`src/state.rs`): `BattlePosition { side, slot }`, `Side::{active_index_of, slot_present, slot_alive, bench_indices, has_alive_reserve}`, `State::focus_instructions`. A present slot whose occupant has fainted and has no bench to replace it is empty: it does not act and cannot be targeted. `has_alive_reserve` equals `visible_alive_pkmn() > 1` without `slot_b`.
- **Decision layer** (`src/decision.rs`, all generations): `SideAction` (`MoveChoice` in singles, `[SlotChoice; 2]` with `doubles`), `get_all_side_options`, `root_get_all_side_options`, `generate_instructions_from_side_actions`, `side_action_to_string`, `side_action_from_string`, `is_none_action`. Search and CLI use only this layer. Singles functions are `#[inline]` wrappers over the existing ones. **Legacy route:** with `doubles`, when neither side has `slot_b` the layer wraps the singles path (`[SlotChoice { c, None }, SlotChoice::NONE]`), so the singles golden corpus is byte-identical in doubles-enabled binaries. Otherwise it calls `crate::engine::doubles::{options, codec, turn}`. Text for a side without `slot_b` is singles text.
- **Action text.** Slot: `none` | `switch <pokemon>` | `<move>[-mega|-tera][,<t>]`. `t` is `0`/`1` for a foe slot and `-1`/`-2` for own slot 0/1 (Showdown style), printed only when the move's target category requires one. Side: `<slot0>;<slot1>`. Preview (`MoveChoice::TeamPreviewDoubles`): `<lead0>,<lead1>,<reserve0>,<reserve1>`. Parsers return `Err`, never panic.
- **State text.** See [State text](../docs/doubles.md#state-text): 29 `=` fields per side without `slot_b`, 55 with it. Load doubles states with `State::try_deserialize`; the legacy `State::deserialize` is unchanged and ignores the suffix.

## Doubles contracts (v3 — frozen)

The v2 contracts above still apply.

- **Multi-target kernel (v3).** Helpers in `src/state.rs`, all `cfg(feature = "doubles")` and with focus semantics: `Side::partner_index`, `Side::partner` (the live `slot_b` occupant), `State::live_active_positions` (side one slot 0, slot 1, side two slot 0, slot 1) and `State::active_at`. `Choice` gains `spread_hit` (set on each hit of a move with more than one apparent recipient; Champions excludes a commanding Tatsugiri) and `ally_target`. A move with several recipients prepares the actor once (status checks, PP plus Pressure per apparent recipient, `before_move`, charge), hits each recipient in order, and closes once (recoil, drain, Life Orb, `after_move`, pivot).
- **Python build (v3.1).** Singles: `maturin develop --features poke-engine/gen4`, upstream signatures unchanged; unlike upstream, `IterativeDeepeningResult.get_safest_move` returns the action with the best worst case, invalid input raises `ValueError`, and the turn counters of `State` default to `-1`, which means 5 turns for an active terrain or Trick Room. Doubles: `maturin develop --no-default-features --features "champions,doubles"` (any genx feature plus `doubles`, through the features forwarded in `poke-engine-py/Cargo.toml`); `--features poke-engine/doubles` does not enable the Python doubles API. No Python input may panic: errors raise `ValueError`.
- **Persistent doubles effects (v3.2).** The side-conditions field may end with `;d:<side>:<slot 0>[:<slot 1>]`, omitted when every value is 0 (see [State text](../docs/doubles.md#state-text)). `<side>` is 13 integers, or 15 when a Lunar Dance is pending (`lunar_dance_0`, `lunar_dance_1` at the end), and `future_strike_source` is 1–12 for Future Sight or 13–24 for Doom Desire. Earlier text stays valid and serializes the same. Occupant data lives in `DamageDealt.occupant_effects` and moves with `SwapSlots`; position, side and battle data live in `Side.doubles_effects`, which `SwapSlots` does not move. `place_position_effect` writes Healing Wish, Lunar Dance and future strikes for the move that ran, its user and its resolved target, so moves called by Sleep Talk, Instruct or Dancer use their own data. `battle_is_over` keeps its values (a gen4 double KO reports -1, as upstream); `State::battle_has_ended()` is true for every terminal state, including the gen4 draw. `battle_is_over() != 0` exactly when `battle_has_ended()`, so search, MCTS and Python treat every final KO, the gen4 draw included, as terminal.
- **Ally view (v3.3).** `State.ally_view_foes: [Abilities; 2]` holds the real foes' effective abilities while `with_ally_pair` runs an ally hit on a same-side view, and is `NONE` elsewhere. It is not serialized, validated or exposed to Python. `neutralizing_gas_active_excluding`, `weather_suppressed`, `any_active_has_ability` and the damage calculation's ability array read it.
- **Dragon Cheer volatiles (v3.4).** `DRAGONCHEER1` (+1 critical-hit stage) and `DRAGONCHEER2` (+2, the ally was Dragon-type when it received the effect) are doubles-only volatiles. An occupant holds at most one of them and `FOCUSENERGY`; `ActiveSlot::validate_common` rejects any other combination, also for Python input (`ValueError`). There is no `DRAGONCHEER` name, and earlier state text stays valid (see [State text](../docs/doubles.md#state-text)).
- **Quash markers (v3.5).** The volatile `SAVEDQUASH` marks the slot whose saved action Quash moved last. It exists only during a mid-turn switch request, on at most one slot, and is removed when the turn resumes or the occupant leaves. `State::validate` and `State::try_deserialize` reject it anywhere else. It has no battle effect, and text without it is unchanged (see [State text](../docs/doubles.md#state-text)).
- **Transform snapshot (v3.6).** `Pokemon.transform_original` holds the species, types, ability, stats, weight and moves that a transformed Pokémon recovers when it leaves the field, in singles and doubles. Its text form is an optional 30th Pokémon field, `,t:<snapshot>` (see [State text](../docs/doubles.md#state-text)), omitted when the Pokémon is not transformed. `Instruction::Transform` stores the previous and the next snapshot, so a second Transform (gen4) keeps the first original and reverses exactly. In singles, read an ability that a transformed Pokémon may not use through `usable_ability` or `focused_abilities`.
- **Timed volatiles (v3.7).** In singles and doubles the volatile-durations field may end with `;t:<disable>:<throat_chop>:<heal_block>:<magnet_rise>:<embargo>:<partial_trap>[:<trap_source>]` (see [State text](../docs/doubles.md#state-text)), omitted when every value is 0; the number of `=` fields does not change and older texts stay valid as untimed volatiles. `VolatileStatusDurations.timed` holds the seven values and moves with `SwapSlots`. The parser and `State::validate()` share their ranges. This is a deliberate singles change: the affected options, blocked moves, timer instructions and state text differ from upstream.
- **Obstruct volatile (v3.8).** In singles and doubles Obstruct applies the volatile `OBSTRUCT` instead of `PROTECT`, so its contact effect does not depend on the last used move (see [State text](../docs/doubles.md#state-text)). Text without the name is read and written as before.
- **Supreme Overlord count (v3.9).** In singles and doubles the volatiles `FALLEN0` to `FALLEN5` hold the fainted teammates, up to five, that a Supreme Overlord holder counted when its ability last started or zero if its initial start was suppressed (see [State text](../docs/doubles.md#state-text)). Without one the damage counts the teammates fainted now, so earlier text is read and written as before. The volatile moves with `SwapSlots` and is removed when the occupant leaves or loses the ability. In doubles builds `ActiveSlot::validate_common` rejects two of them, also for Python input (`ValueError`). This is a deliberate singles change: the switch-in instructions and state text of a holder differ from upstream.
- **Newly switched volatile (v3.10).** In singles and doubles the volatile `NEWLYSWITCHED` marks a Pokémon that came in during the turn, so an end-of-turn effect can skip it as Showdown's `activeTurns` does (see [State text](../docs/doubles.md#state-text)). It is removed after the end of turn. A doubles state always sets it; a singles state only when Speed Boost can be in play. Text without it is read and written as before. This is a deliberate singles change: the switch instructions and paused state text of those battles differ from upstream.

## Shared code rules

- **Runtime guard.** Doubles behavior in code shared with singles goes behind `cfg(feature = "doubles")` and, at runtime, `is_doubles_state(state)` (true when either side has `slot_b`). A singles state in a doubles-enabled binary must take exactly the singles path.
- **Damage modifiers.** Doubles damage uses the 4096-based chain in `damage_calc.rs`. Every ability or item damage modifier in `ability_modify_attack_being_used`, `ability_modify_attack_against`, `item_modify_attack_being_used` and `item_modify_attack_against` that the chain also applies sits behind `if !is_doubles`, so it applies once. Add a new modifier to both routes.
- **Champions data.** Champions move data lives in the shared `MOVES` table through `apply_champions_modifiers` in `src/choices.rs` and applies to singles and doubles. Check each entry against `data/mods/champions/moves.ts`. Do not add per-format copies; behavior that differs by format goes behind `is_doubles_state`.
- **Effective abilities and items.** In doubles, read abilities through the suppression-aware helpers (`effective_ability_at`, `effective_ability_focused`) and held items through `doubles_item_active`, so Neutralizing Gas, Klutz, Embargo and Ability Shield are seen from every slot.
- **Terminal states.** The doubles turn driver stops actions and residuals with `battle_has_ended()`; scoring keeps `battle_is_over()`.

## Status

Parts 1 and 2 are complete. The [mechanics matrix](../docs/doubles.md) lists each mechanic as `done+tested` with its tests or as `deferred` with its reason, including the remaining approximations.
