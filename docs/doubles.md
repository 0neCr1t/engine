# Doubles mechanics and compatibility

Part 1 ships the genx doubles model, legal actions, turn resolution and search behind Cargo's `doubles` feature. Champions VGC Regulation M-D is the priority format. Part 2 completes the effects that depend on more than one active per side.

References in the matrix are from Pokémon Showdown commit `7aa073f` unless they start with `src/` or name a repository file. `C` means Champions, also the engine ruleset selected by `bss`. Generation ranges describe mechanics where the named move, ability or item is available. `todo` means implementation or verification is pending. `stub` describes the planned part-1 approximation, with the complete effect scheduled for part 2. Mark a row `done+tested` after its implementation and focused tests land.

## Mechanics matrix

| Mechanic | Source | Gens | Status | Part | Notes |
| --- | --- | --- | --- | --- | --- |
| Feature gates | `Cargo.toml`, `src/lib.rs`, `Makefile` | 1–9, C | done+tested | 1 | Genx supports doubles. Gen1–3 with the feature stop at `compile_error!`. `make test`/`test_ci` run every genx feature with `doubles`. |
| Two active slots, focus and replay | `sim/pokemon.ts:791`, `src/state.rs` (`ActiveSlot`, `swap_slots`), `src/instruction.rs` (`SwapSlots`) | 4–9, C | done+tested | 1 | One roster per side. `SwapSlots` is self-inverse. Helpers `active_index_of`, `slot_present`, `slot_alive`, `bench_indices`, `has_alive_reserve`, `focus_instructions`. Mechanics must follow the focus protocol in `AGENTS.md`. |
| Versioned state and action codecs | `src/state.rs` (`try_deserialize`), `src/genx/doubles/codec.rs`, `sim/side.ts:661` | 4–9, C | todo | 1 | State codec done+tested (see State text). Action codec pending in `codec.rs`. The legacy singles codecs are unchanged. |
| Legal moves, recharge, charge, lock and Struggle | `sim/side.ts:557`, `data/moves.ts:18218`, `src/genx/state.rs:491`, `src/genx/state.rs:1311` | 4–9, C | todo | 1 | Enforce PP, disabled moves, Encore, Taunt, Choice lock and Assault Vest per slot. Live recharge passes still advance the turn. Struggle needs its own fallback. |
| Target categories and selection | `sim/dex-moves.ts:6`, `sim/battle-actions.ts:3`, `sim/battle.ts:2432`, `sim/side.ts:661` | 4–9, C | todo | 1 | Generate all 15 target categories. Validate the category and live slot against the current state. |
| Retarget a fainted foe | `sim/battle.ts:2470`, `sim/pokemon.ts:812` | 4–9, C | todo | 1 | Redirect to the only remaining live foe in doubles, or fail if neither remains. |
| Fainted ally target | `sim/battle.ts:2470` | 4–9, C | stub | 2 | Part 1 fails the action. Implement the `adjacentAllyOrSelf` fallback to self where the generation allows it. |
| Hits against the selected foe | `sim/battle-actions.ts:617`, `src/genx/generate_instructions.rs:2039` | 4–9, C | todo | 1 | Reuse the focused hit kernel. Each branch reads the actor and target as of that action. |
| Selected ally, damage, and primary effects | `sim/battle.ts:2432`, `src/genx/damage_calc.rs:612`, `data/moves.ts:8405` | 4–9, C | todo | 1 | Use both combatants' stats and apply HP or primary effects to the actual recipient. Keep actor bookkeeping on the actor. |
| Ally-target move prologue | `src/genx/generate_instructions.rs` (`generate_instructions_from_move`), `src/genx/doubles/ally.rs` | 4–9, C | stub | 2 | Part 1 shares Encore/Taunt, `actor_cannot_move`, PP (no Pressure on allies), status, accuracy and damage outcomes with singles; the actor and the ally are alive on entry. Missing against an ally: `before_move` (ability, item other than Choice lock, `choice_before_move`, `modify_choice`, attack modifiers, Tera floor, the ally's Protect family and Substitute), charge moves, Truant, Sleep Talk, `use_damage_dealt` reset, `move_has_no_effect` beyond Electric vs Ground and powder vs Grass, `choice_special_effect`, multi-hit, drain, recoil and secondaries. These read the defender in singles, so sharing them needs a defender parameter. |
| Move, switch and transformation order | `sim/battle-queue.ts:173`, `sim/battle.ts:419` | 4–9, C | todo | 1 | Resolve phases and move priority. Branch uniformly over tied actors. Skip an action when its actor has fainted or been replaced. |
| Dynamic Speed | `sim/battle.ts:2993` | 8–9, C | todo | 1 | Re-evaluate pending actions against each branch. Earlier generations fix move order when the phase starts, with the gen7 Mega exception. |
| Speed after Mega Evolution | `sim/battle-queue.ts:258`, `sim/battle.ts:2929` | 6–7, C | todo | 1 | Gen6 uses pre-Mega Speed for the move. Gen7 and Champions use post-Mega Speed. |
| Trick Room order | `sim/pokemon.ts:662`, `data/mods/champions/scripts.ts:218` | 4–9, C | todo | 1 | Showdown uses the generation's Speed sort key. Champions uses negative Speed. |
| Priority and order-dependent moves | `sim/battle.ts:2690`, `src/genx/choice_effects.rs:560`, `data/items.ts:1247` | 4–9, C | todo | 1 | Apply focused priority and target-relative order for effects such as Sucker Punch and Payback. Custap needs an actor-specific ordering hook. |
| One Mega per side per battle | `sim/battle-actions.ts:1956`, `sim/side.ts:791` | 6–7, C | todo | 1 | Prune joint double-Mega choices. Mega at the eligible position, by Speed. Track use across switches and KOs. |
| Terastallization | `sim/battle-actions.ts:1982`, `data/mods/champions/scripts.ts:352` | 9, C | todo | 1 | One Tera per side when enabled by `terastallization`. Champions has no Tera. A move uses at most one transformation suffix. |
| Voluntary switches | `sim/side.ts:926`, `src/genx/generate_instructions.rs:239` | 4–9, C | todo | 1 | Select a living bench Pokémon. Exclude both occupants and duplicate destinations. Apply entry hazards to the entrant. |
| Trapping by live adjacent foes | `data/abilities.ts:196`, `data/abilities.ts:2517`, `data/abilities.ts:4157`, `sim/pokemon.ts:2291` | 4–9, C | todo | 1 | Check both live foes, local locks and trapping immunities. Ghost immunity is generation gated. |
| Trapping source and cleanup | `data/conditions.ts:208`, `data/conditions.ts:222`, `src/genx/generate_instructions.rs:345` | 4–9, C | stub | 2 | Existing single-foe cleanup has no source identity. Handle release by the actual source, including the ally case. |
| Pivot, Baton Pass and Shed Tail | `sim/battle-actions.ts:93`, `sim/battle-actions.ts:1370`, `sim/battle.ts:2954` | 4–9, C | todo | 1 | `run_move` uses `has_alive_reserve()`. After a pivot each slot that has not acted saves its action in `switch_out_move_second_saved_move` + `saved_move_target` (pending recharge = `RECHARGE`) through focused instructions. The next decision is that slot's switch, the other side passes. The driver then resumes saved actions by Speed (gen4–7 recalculated: documented difference) and clears them. Singles save instructions on the focused foe are neutralised by the driver. |
| Forced drag and replacement identity | `sim/battle.ts:2884`, `src/genx/generate_instructions.rs:1273` | 4–9, C | todo | 1 | Exclude both actives from the forced bench pick. Cancel the displaced actor's action. Full switch-in interactions follow in part 2. |
| Faint replacements and passes | `sim/battle.ts:2557`, `sim/battle.ts:2927`, `sim/side.ts:1345` | 4–9, C | todo | 1 | Replace after the queued turn ends. Make `min(fainted slots, available bench)` distinct switches. The waiting side passes. |
| Grouped entry and Speed-ordered hooks | `sim/battle-actions.ts:208`, `sim/battle-actions.ts:228` | 4–9, C | stub | 2 | Part 1 runs switches and replacements one at a time by Speed, each with its hooks. VGC preview installs the four leads, then runs entry abilities and items by Speed (as BSS preview). Grouped entry is part 2. |
| Single-foe entry effects and Intimidate | `data/abilities.ts:2194`, `src/genx/abilities.rs:1400` | 4–9, C | stub | 2 | Part 1 uses one focused live foe. Intimidate needs both foes, Trace needs its eligible target set, and entry hooks must run once per entrant. |
| Neutralizing Gas, Air Lock and Cloud Nine | `sim/battle.ts:376`, `sim/field.ts:106`, `data/abilities.ts:2906` | 4–9, C | stub | 2 | Existing suppression sees the focused pair. Full suppression must scan living actives, independent of focus, and handle a source leaving the field. |
| End of turn | `sim/battle.ts:2917`, `src/genx/generate_instructions.rs` (`add_end_of_turn_instructions`) | 4–9, C | todo | 1 | Two passes. Pass A: singles residuals with slot 0 in focus on both sides; field and side timers tick once. Pass B: the same per-active effects with slot 1 in focus, without field or side timers, inside a minimal `cfg(doubles)` scope (singles compiles unchanged). Real Speed order between slots is part 2. |
| One-turn volatiles and Protect counters | `data/moves.ts:13966`, `src/genx/generate_instructions.rs:3491`, `src/genx/generate_instructions.rs:3555` | 4–9, C | todo | 1 | Covered by end-of-turn pass B: Protect, Flinch and Roost expire and each slot keeps its own Protect streak. |
| Wish, Healing Wish and Lunar Dance | `data/moves.ts:8354`, `data/moves.ts:10570`, `data/moves.ts:20922` | 4–9, C | stub | 2 | Wish tracks the recipient position. Part 1 resolves slot 0 Wish and inherits singles Healing Wish behavior. Scope both entry-heal effects by position. |
| Future Sight and Doom Desire | `data/moves.ts:6408`, `data/conditions.ts:379`, `src/genx/choice_effects.rs:996` | 4–9, C | stub | 2 | Store the target position and original caster. Current attacker-slot storage and slot 0 residuals cannot recover cross-slot destinations. |
| Leech Seed | `data/moves.ts:10209`, `src/genx/generate_instructions.rs:3217` | 4–9, C | stub | 2 | Track the source position, including across switches, for the recipient of the heal. Singles residuals assume the opposite focused slot. |
| White Herb and post-move hooks | `data/items.ts:7684`, `src/genx/generate_instructions.rs:3819` | 4–9, C | stub | 2 | Pairwise reuse checks the focused actor and foe. Complete the scan for effects on other slots. |
| All-target boost reset and roster cures | `data/moves.ts:8162`, `src/genx/choice_effects.rs:1410` | 4–9, C | stub | 2 | Haze needs both actives. Team cures must reset Toxic counters on the affected position. |
| Terminal result and simultaneous final KOs | `sim/battle.ts:2677`, `src/state.rs:1359` | 4 / 5–9, C | stub | 2 | Part 1 uses singles `battle_is_over`. Final double KO (gen4 draw, gen5+ last faint wins) is part 2. |
| Champions VGC Regulation M-D and preview | `config/formats.ts:71`, `data/mods/champions/rulesets.ts:43`, `sim/dex-formats.ts:316`, `sim/side.ts:1042` | C / VGC | todo | 1 | Two leads and two reserves selected from six. Apply level 50 and Champions Stat Points. Use one Mega per side, with no Tera. |
| Team validation | `data/mods/champions/rulesets.ts:43`, `data/rulesets.ts:789`, `data/rulesets.ts:839` | C / VGC | todo | 1 | Proposed consumer responsibility for team legality, base-species and held-item uniqueness, level and stats. The engine validates the preview selection and in-battle choices. |
| Champions status rules and data | `data/mods/champions/conditions.ts:2`, `data/mods/champions/scripts.ts:3`, `data/mods/champions/moves.ts:836` | C | todo | 1 | Reuse generation-gated engine behavior and verify 1/8 full paralysis, sleep and freeze duration, the PP cap, and move data used by fixtures. |
| Curse targeting by user type | `sim/battle-queue.ts:263`, `data/moves.ts:3269` | C | todo | 1 | Non-Ghost Curse is self-targeted in Champions. Verify the type at action selection and execution as applicable. |
| Search, CLI and binding | `src/decision.rs`, `src/search.rs:34`, `src/mcts.rs:133`, `src/mcts_threaded.rs:253`, `src/io.rs:227` | 4–9, C | todo | 1 | Search and CLI use only `src/decision.rs`. Monothread MCTS `ChoiceIndex` is `u8` in singles and `u16` with doubles. Score both slots and count the roster and shared fields once. Binding: part 2. |
| Pursuit intercept | `data/moves.ts:14374`, `sim/battle.ts:2970` | 4–7 | todo | 1 / 2 | Part 1: in the switch phase, before a foe leaves, each live Pursuit user on the opposing side that has not acted hits the leaver (singles double power) and counts as acted; a fainted leaver does not switch. Pivot interception is a part 2 stub. |
| Spread damage and multi-target effects | `sim/battle-actions.ts:617`, `sim/battle-actions.ts:1791`, `data/mods/gen4/scripts.ts:47`, `data/mods/champions/scripts.ts:376` | 4–9, C | stub | 2 | Part 1 hits one target: the foe in the same slot index if alive, otherwise the other. Part 2 resolves eligible recipients and the spread modifier. |
| Doubles screens | `data/moves.ts:10322`, `data/moves.ts:14847`, `src/genx/damage_calc.rs:656` | 4–9, C | stub | 2 | Pairwise formula inherits the singles screen multiplier. Apply the doubles multiplier to protected targets, including allied hits where applicable. |
| Follow Me, Rage Powder, Spotlight, Lightning Rod, Storm Drain | `data/moves.ts:6045`, `data/moves.ts:14603`, `data/moves.ts:17770`, `data/abilities.ts:2344`, `data/abilities.ts:4647` | 4–9, C | todo | 2 | Resolve redirection across all eligible actives. |
| Powder immunity | `data/moves.ts:14626`, `data/items.ts:5484` | 6–9, C | todo | 2 | Apply Safety Goggles and Grass-type immunity to Rage Powder and other powder effects. |
| Redirection bypass | `sim/battle.ts:2475`, `data/moves.ts:17142` | 8–9, C | todo | 2 | Stalwart, Propeller Tail and Snipe Shot. |
| Wide Guard, Quick Guard, Mat Block, Crafty Shield | `data/moves.ts:20815`, `data/moves.ts:14494`, `data/moves.ts:10990`, `data/moves.ts:3146` | 5–9, C | todo | 2 | Identify each guard's protected set, triggers and lifetime. |
| Helping Hand and Ally Switch | `data/moves.ts:8579`, `data/moves.ts:302`, `sim/battle.ts:1621` | 4–9, C | todo | 2 | Ally Switch moves occupants and their effects. Position-scoped Wish and Future Sight stay at their positions. |
| After You, Quash and Instruct | `data/moves.ts:195`, `data/moves.ts:14459`, `data/moves.ts:9646` | 5–9, C | todo | 2 | Change or repeat queued actions by actor identity. |
| Specialized ally-target moves | `data/moves.ts:5739`, `data/moves.ts:1150`, `data/moves.ts:13567`, `data/moves.ts:3394`, `data/moves.ts:2593`, `data/moves.ts:591`, `data/moves.ts:137` | 4–9, C | todo | 2 | Fling, Beat Up, Pollen Puff, Decorate, Coaching, Aromatic Mist and Acupressure need move-specific behavior. Complete contact, secondaries and reactive hooks on allies. |
| Life Dew, Jungle Healing, Howl and Dragon Darts | `data/moves.ts:10293`, `data/moves.ts:9863`, `data/moves.ts:9015`, `data/moves.ts:4124`, `sim/pokemon.ts:778` | 8–9, C | todo | 2 | Resolve allied groups and Dragon Darts' separate target selection. |
| Scripted and random targets | `sim/battle.ts:2523`, `src/genx/choice_effects.rs:1323`, `data/moves.ts:13087` | 4–9, C | stub | 2 | Default single-foe behavior is approximate. Counter and similar moves need the last valid damage source. Random opposing targets need probability branches. |
| Telepathy, Friend Guard, Plus/Minus, Power Spot, Battery, Steely Spirit, Flower Gift | `data/abilities.ts:4943`, `data/abilities.ts:1534`, `data/abilities.ts:3318`, `data/abilities.ts:2644`, `data/abilities.ts:3413`, `data/abilities.ts:342`, `data/abilities.ts:4600`, `data/abilities.ts:1383` | 4–9, C | todo | 2 | Add partner prevention, damage modifiers and boosts. |
| Ruin abilities and field auras | `sim/battle.ts:376`, `src/genx/abilities.rs:1861`, `src/genx/abilities.rs:2318` | 6–9, C | stub | 2 | Pairwise damage modification misses providers outside the acted-on pair. |
| Commander | `data/abilities.ts:604`, `data/conditions.ts:830`, `data/mods/champions/scripts.ts:44` | 9, C | todo | 2 | Handle targeting and action eligibility of the commanded pair. |
| Dancer, Receiver, Power of Alchemy, Costar and Perish Body | `data/abilities.ts:829`, `data/abilities.ts:3788`, `data/abilities.ts:3401`, `data/abilities.ts:698`, `data/abilities.ts:3228` | 7–9, C | todo | 2 | Follow the actor or recipient of the activation. |
| Healer, Hospitality, Curious Medicine, Symbiosis and Victory Star | `data/abilities.ts:1818`, `data/abilities.ts:1875`, `data/abilities.ts:772`, `data/abilities.ts:4849`, `data/abilities.ts:5315` | 5–9, C | todo | 2 | Add ally effects for status, entry, items and accuracy. |
| Veils, Armor Tail, Dazzling and Queenly Majesty | `data/abilities.ts:234`, `data/abilities.ts:4798`, `data/abilities.ts:1420`, `data/abilities.ts:3190`, `data/abilities.ts:215`, `data/abilities.ts:864`, `data/abilities.ts:3717` | 5–9, C | todo | 2 | Apply team immunities and priority blockers from any eligible provider. |
| Weakness Policy, Eject Pack/Button, Red Card, Room Service and Adrenaline Orb | `data/items.ts:7622`, `data/items.ts:1717`, `data/items.ts:1692`, `data/items.ts:5172`, `data/items.ts:5336`, `data/items.ts:111` | 5–9, C | todo | 2 | Cover slot-aware triggering, queues, and switch conflicts. |
| Court Change, Tailwind and Fake Out/Protect interactions | `data/moves.ts:3035`, `data/moves.ts:18882`, `data/moves.ts:5093`, `data/moves.ts:13966` | 4–9, C | todo | 2 | Verify effects that modify a side, interact with multiple targets or depend on precise ordering. |

## Action text

A regular doubles action is `<slot0>;<slot1>`. A slot is `none`, `switch <pokemon>`, or `<move>[-mega|-tera][,<target>]`. Targets `0` and `1` are foe slots; `-1` and `-2` are own slots 0 and 1 (`SlotTarget::Foe(i)` / `SlotTarget::Own(i)`). The target is printed only when the move's category requires one; the parser rejects missing, extra or out-of-range tokens and a target where none applies. A preview action (`MoveChoice::TeamPreviewDoubles`) is `<lead0>,<lead1>,<reserve0>,<reserve1>`. A side without `slot_b` keeps the singles action text. `integration-api` currently reads any non-zero target as the right foe; it adapts in part 2.

`normal` and `any` can select a foe or the other allied slot. `adjacentFoe` selects a foe. `adjacentAlly` selects the other allied slot. `adjacentAllyOrSelf` can select either own slot. Curse needs a target only when the user is Ghost. The remaining categories are `self`, `allies`, `allySide`, `foeSide`, `allAdjacent`, `allAdjacentFoes`, `all`, `randomNormal`, `scripted` and `allyTeam`.

## State text

The state envelope is `side_one/side_two/weather/terrain/trick_room/team_preview`. A side has exactly 29 (`SINGLES_SIDE_FIELDS`) or 55 (`DOUBLES_SIDE_FIELDS`) `=`-separated fields; any other count is an error. The first 29 are the singles fields with slot 0 in focus. With `slot_b` follow 26 more:

1. Slot 1, 25 fields in singles order: `active_index`, volatiles, volatile durations, substitute health, the 7 boosts, wish turns, wish amount, future sight turns, future sight index, force switch, saved move, baton passing, shed tailing, force trapped, last used move, slow U-turn; then `protect`, `toxic_count` and `saved_move_target`.
2. Slot 0 `saved_move_target`.

A `SlotTarget` is `none`, `0`, `1`, `-1` or `-2`. `damage_dealt` is not serialized for either slot. Mixed states (one side with `slot_b`, one without) are valid.

`State::try_deserialize(&str) -> Result<State, String>` (doubles only) validates every field and nested codec (counts, numbers, enum names, roster and move indices, distinct slot occupants) before use and never panics; `serialize(try_deserialize(s)?) == s` for canonical output. It reads a volatile list without the legacy trailing `NONE`. The legacy `State::deserialize` is unchanged and drops the doubles suffix.

## Branching bounds

- With four move slots, at most three explicit targets per move, one optional transformation variant per move and four bench entries, the loose bound is `4 × 3 × 2 + 4 = 28` options per slot and `784` per side before pruning. If a feature combination exposes both Mega and Tera for a move, the corresponding bound is `40` and `1600`. In six-to-four play there are at most two living bench entries after preview.
- Part 1's preview enumerates an unordered lead pair and reserve pair, `C(n,2) × C(n−2,2)`, or 90 for six eligible Pokémon. Assign the lead positions deterministically. Enumerating both lead orders would give 180. This is a search approximation where slot-asymmetric stubs make the two lead orders differ.
- For `k = min(fainted slots, living bench)`, there are at most `C(fainted slots,k) × P(living bench,k)` distinct replacement choices when every assignment is legal.
- Four actors give at most 24 move actor orders. At each tied ordering step, each of `m` tied choices receives weight `1/m`. Switch and transformation phases have their own ordering. A two-way Mega tie followed by a four-way move tie can give 48 paths before effect probabilities. Damage rolls, status branches and replacements add independent branching. Each generated action pair's final branch weights sum to 100 per cent within floating-point tolerance.

## Security bounds and known limits

### Doubles

- **External entry validation:** Untrusted state text must enter through `State::try_deserialize`. Callers constructing a `State` directly in Rust must call `State::validate()` before invoking the engine; `doubles::turn` and `doubles::ally` omit per-turn `validate()` on the hot path, while `doubles::preview` validates once on entry. `State::try_deserialize` and `State::validate()` enforce the same bounds (including PP down to `-16` for Pressure, distinct slot occupants, bounded counters/stats/HP, and valid `SlotTarget`s).
- **Runtime guards:** Out-of-range targets (`slot >= 2`) and illegal or duplicate `MoveMega` choices do not panic or multiply transformation branches.
- **Pain Split (`hp > maxhp`, part 2):** Singles `choice_effects` sets `hp = (hp_a + hp_d) / 2` without clamping to `maxhp`. Hot paths tolerate this during search, but serializing and re-loading such a state via `State::try_deserialize` fails `hp <= maxhp` until Pain Split is clamped in part 2.
- **Combinatorial worst case:** Under `branch_on_damage = true` with four speed-tied multi-outcome actors, branching can reach tens of thousands of outcomes deduplicated in `O(N^2)` by `combine_duplicate_instructions`; untrusted callers should enforce external time/budget limits.

### Legacy singles (unchanged by singles contract)

- `State::deserialize` panics on malformed input (legacy fixtures include `hp=0,maxhp=0`). The CLI/REPL routes 6-part, 29-field-per-side inputs to `State::deserialize` and everything else to `State::try_deserialize`.
- When neither side has `slot_b`, `decision::generate_instructions_from_side_actions` routes to `generate_instructions_from_move_pair`, retaining legacy panics on `MoveChoice::TeamPreviewDoubles`, `MoveChoice::MoveMega` without a Mega Stone (also reachable via `side_action_from_string` on a singles side), and unvalidated `State` structs.
- Under `champions`, `common_pkmn_stat_calc` uses `u16` arithmetic, so Mega-evolving a level-100 Pokémon with raw `ev = 252` (outside Champions' `0..=32` stat points) can overflow in debug builds.

## One-active oracle

With `doubles`, `src/decision.rs` sends any state where neither side has `slot_b` through the singles path, so the golden corpus stays byte-identical. Keep a separate test that exercises the doubles driver directly on one-active sides. Compare canonical state transitions and branch probabilities to the singles result when the rules agree.

| Case | Expected comparison |
| --- | --- |
| Ordinary moves, misses, status, hits and Protect | Same branch outcomes and weights when the targeted effects use the same singles helpers. |
| Speed-ordered switches, Mega ties and gen6 pre-Mega Speed | The doubles queue can differ from singles' fixed side order, deterministic Mega ties and singles timing. |
| Gen8+ Speed and target-relative priority | The next actor can change after a Speed or priority effect. Singles fixes its two-action order. |
| Preview | Legacy BSS picks three, including one lead. VGC preview requires two active slots and selects four. |
| Single-active damage oracle | Spread uses the documented single-target fallback. Screen behavior and other part-2 stubs are documented in the matrix. |
| Pursuit, pivots, recharge and final double KO | Record intentional queue and terminal-rule differences in targeted tests. |
| Serialization | Compare the canonical legacy bytes. Legacy volatile normalization and omitted transient damage bookkeeping can affect an arbitrary string or an internal-state comparison. |
