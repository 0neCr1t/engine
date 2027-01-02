# State text format

`State::serialize` writes a battle state as one line of text. The CLI, the
Python binding (`State.to_string`, `State.from_string`) and the test data use
the same format. This document covers singles. Doubles adds optional fields,
described in [State text](doubles.md#state-text).

## Reading and writing

| Function | Builds | Invalid input |
| --- | --- | --- |
| `State::try_load` | all | Returns `Err`. Never panics. The CLI, the REPL and Python in singles builds use it. |
| `State::try_deserialize` | all | Returns `Err`. Never panics. Python uses it in doubles builds. |
| `State::deserialize` | all | Panics, or silently uses a default (see [Names](#names)). Use it only with trusted text. |

`State::try_load` checks the text with `State::try_deserialize` and then reads a
singles state with `State::deserialize`, so valid singles text loads as that
reader always loaded it. `State::validate` checks a state built in Rust or
Python. The checked readers require the field counts given below;
`State::deserialize` ignores extra fields.

Names are read without regard to case and written in upper case. Booleans are
`true` or `false`, in lower case. There are no spaces.

## State

Six required fields separated by `/`:

```
side_one/side_two/weather/terrain/trick_room/team_preview
```

| Field | Format | Notes |
| --- | --- | --- |
| `weather` | `<name>;<turns>` | `-1` turns means indefinite. |
| `terrain` | `<name>;<turns>` | |
| `trick_room` | `<active>;<turns>` | `<active>` is a boolean. |
| `team_preview` | boolean | |

Gen2 and gen3 append an optional seventh field, `/eot`, while a replacement
is pending after a mid-turn KO. The end of turn resumes once the replacement
is on the field. Omission means there is no deferred end of turn, including
in older states and states waiting to replace Pokémon that fainted to residuals.

## Side

29 fields separated by `=`:

| Index | Field | Notes |
| --- | --- | --- |
| 0–5 | Pokémon | See [Pokémon](#pokémon). |
| 6 | `active_index` | 0–5. |
| 7 | side conditions | See below. |
| 8 | volatile statuses | Names separated by `:`. Empty when there are none. `FALLEN0` to `FALLEN5` hold the Supreme Overlord count and `NEWLYSWITCHED` marks a Pokémon that came in during the turn, both described in [State text](doubles.md#state-text). |
| 9 | volatile durations | `confusion;encore;lockedmove;slowstart;taunt;yawn`, then optional parts described in [State text](doubles.md#state-text). `confusion` counts the attempts to move made while confused. Gen1 can add a [partial trap lock](#partial-trap-lock). |
| 10 | `substitute_health` | |
| 11–17 | boosts | Attack, Defense, Special Attack, Special Defense, Speed, accuracy, evasion. |
| 18, 19 | Wish | Turns, then HP to heal. |
| 20, 21 | Future Sight or Doom Desire | Turns, then roster index of the user. The move is [inferred from the moves of the user](engine-notes.md#move-approximations). |
| 22 | `force_switch` | Boolean. |
| 23 | `switch_out_move_second_saved_move` | Move name or `NONE`. |
| 24 | `baton_passing` | Boolean. |
| 25 | `shed_tailing` | Boolean. |
| 26 | `force_trapped` | Boolean. See [Root-only flags](#root-only-flags). |
| 27 | `last_used_move` | `move:<0-3>`, `move:none` or `switch:<0-5>`. The number is a move or roster index, not a name. From gen3, `move:none` can carry the optional `;attempted` suffix after a flinched first move attempt. |
| 28 | `slow_uturn_move` | Boolean. See [Root-only flags](#root-only-flags). |

Side conditions are 19 integers separated by `;`, in this order: `aurora_veil`,
`crafty_shield`, `healing_wish`, `light_screen`, `lucky_chant`, `lunar_dance`,
`mat_block`, `mist`, `protect`, `quick_guard`, `reflect`, `safeguard`, `spikes`,
`stealth_rock`, `sticky_web`, `tailwind`, `toxic_count`, `toxic_spikes`,
`wide_guard`.

The writer ends a non-empty volatile list with `:` and writes no `;` after
`wide_guard`. All readers accept one extra trailing `;` there on a side with 29
fields.

`State::deserialize` turns the empty item after the last `:` into a `NONE`
volatile, so writing the state again adds `NONE:` to the list. This has no
effect on the battle. `State::try_deserialize` does not add it.

### Partial trap lock

Gen1 ends the volatile durations with an optional part, `;p:<slot>:<uses>:<damage>`,
on the side that has to repeat Bind, Clamp, Fire Spin or Wrap:

| Value | Range | Meaning |
| --- | --- | --- |
| `slot` | 0–3 | Move slot of the user. |
| `uses` | 1–4 | Uses so far, the first hit included. |
| `damage` | 0–32767 | Damage of every use. 0 against a Ghost held by Bind or Wrap. |

It has an effect only while the other side has the volatile `PARTIALLYTRAPPED`.
Omission means that the user is free, as in older texts. `State::deserialize`
panics on an invalid value, the checked readers return `Err` and Python raises
`ValueError`. Other generations neither write nor read it.

## Pokémon

29 fields separated by `,`:

| Index | Field | Notes |
| --- | --- | --- |
| 0 | species | `NONE` with `0` HP marks an empty or unselected team-preview slot, so `Last Respects` and `Supreme Overlord` do not count it as fainted. |
| 1 | level | |
| 2, 3 | current types | `TYPELESS` when there is no second type. |
| 4, 5 | base types | Restored when the Pokémon leaves the field. |
| 6, 7 | HP, maximum HP | |
| 8 | current ability | |
| 9 | base ability | Restored when the Pokémon leaves the field. Mega Evolution changes it too. |
| 10 | item | |
| 11 | nature | |
| 12 | EVs | `hp;atk;def;spa;spd;spe`. Empty means 85 each, or 11 each in Champions. Checked Champions states accept 0–32 stat points per field. |
| 13–17 | stats | Final Attack, Defense, Special Attack, Special Defense and Speed, not base stats. |
| 18 | status | |
| 19 | `rest_turns` | 0 when the sleep does not come from Rest. |
| 20 | `sleep_turns` | |
| 21 | weight in kg | |
| 22–25 | moves | `<name>;<disabled>;<pp>`. |
| 26 | `mega_evolved` | Boolean. |
| 27 | `terastallized` | Boolean. |
| 28 | Tera type | |

A transformed Pokémon has a 30th field with its original data. See
[State text](doubles.md#state-text).

## Names

| Kind | Values |
| --- | --- |
| Weather | `NONE`, `SUN`, `RAIN`, `SAND`, `HAIL`. All engines except gen3 also define `SNOW`, `HARSHSUN` and `HEAVYRAIN`; gen4 and later also `DELTASTREAM`. |
| Terrain | `NONE`, `ELECTRICTERRAIN`, `PSYCHICTERRAIN`, `MISTYTERRAIN`, `GRASSYTERRAIN`. Gen3 defines only `NONE`. |
| Status | `NONE`, `BURN`, `SLEEP`, `FREEZE`, `PARALYZE`, `POISON`, `TOXIC` |

The checked readers and Python reject an unknown name. Python objects also
ignore case, spaces, hyphens and other punctuation in species, move, ability,
item, nature, type, status, weather and terrain names, so `Rough Skin` reads as
`ROUGHSKIN`. Gen1 and gen2 define no abilities and gen1 no items, so their
builds reject any real one. `State::deserialize` panics on an unknown status,
nature, weather or terrain, and replaces other unknown names without a warning:

| Kind | Replacement |
| --- | --- |
| Species, move, volatile | `NONE` |
| Type | `TYPELESS` |
| Item | `UNKNOWNITEM` (`NONE` in gen1) |
| Ability | `NONE` (`NOABILITY` in gen1 and gen2) |

With `State::deserialize` a misspelled move therefore becomes an empty slot.

## Counters

- Wish starts at 2 and Future Sight at 3. Both go down at the end of each turn.
- Rest sets `rest_turns` to 3, or to 2 in gen1. In a state that no check has
  read, a value outside 0–3 panics when the Pokémon tries to move.

`State::try_deserialize` and `State::validate` check these ranges. A doubles
state is one with a side of 55 fields:

| Value | Range |
| --- | --- |
| Level | 1–100 |
| Maximum HP | 0–2047; at least 1 in a doubles state |
| HP | 0 to maximum HP |
| Stats | 1–4095 |
| PP | -16 to 64 |
| `rest_turns` | 0–3 |
| `sleep_turns` | 0 to `MAX_SLEEP_TURNS`, which depends on the generation |
| Weight | Finite, 0 or more |
| Boosts | -6 to 6 |
| Substitute health, Wish HP | 0–2047 |
| Wish turns | 0–2 |
| Future Sight turns | 0–3 |
| Durations | `confusion` 0–5, `encore`, `lockedmove` and `taunt` 0–2 (`taunt` 0–1 in gen3), `slowstart` 0–6, `yawn` 0–1 |
| Weather turns | -1 to 16; `0` is rejected while weather is active |
| Terrain and Trick Room turns | -1 to 16; 0–16 in a doubles state; at least 1 while active |
| Aurora Veil, Light Screen, Reflect, Tailwind | 0–8 |
| Lucky Chant, Mist, Safeguard | 0–5 |
| Spikes | 0–3 |
| Toxic Spikes | 0–2 |
| `protect` | 0–64 |
| `toxic_count` | 0–100; 0–64 in a doubles state |
| Other side conditions | 0–1 |

They also require a move as `last_used_move` while Encore is active,
`slowstart` of at least 1 while Slow Start is active, and at least one Pokémon
with positive HP on each side while `team_preview` is `true`. In a singles state
where one side has `force_switch` and the other has a
`switch_out_move_second_saved_move`, the active Pokémon of that other side must
have the move. In gen1 builds, validation also rejects non-gen1 species (other
than `NONE`), the `STELLAR` type, moves that boost or lower Special Defense, and
charge moves that the gen1 engine does not implement. In gen2 builds, validation
rejects the `STELLAR` type and charge moves that the gen2 engine does not
implement. In gen3 builds, it rejects charge moves that the gen3 engine does not
implement.

## Root-only flags

The engine never sets `force_trapped` or `slow_uturn_move`. The caller sets them
to describe the current decision, and only the functions that list the options at
the root of a search read them (`State::root_get_all_options` in singles).

- `force_trapped` removes the switches of that side.
- `slow_uturn_move` limits that side to the moves of its active Pokémon. Use it
  when the foe's pivot move has just resolved and this side still has to move.

## Data that is not written

`damage_dealt` is lost, so moves such as Counter see no earlier damage after a
reload. The reader recomputes `use_last_used_move` and `use_damage_dealt`; see
[Conditional tracking](engine-notes.md#conditional-tracking).

## Example

One Pokémon:

```
alakazam,100,Psychic,Typeless,Psychic,Typeless,251,251,NONE,NONE,LIFEORB,SERIOUS,252;0;252;0;4;0,121,148,353,206,365,None,0,0,25.5,PSYCHIC;false;16,GRASSKNOT;false;32,SHADOWBALL;false;24,HIDDENPOWERFIRE70;false;24,false,false,Normal
```

The fields of a side after its six Pokémon, with no active effects:

```
0=0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0==0;0;0;0;0;0=0=0=0=0=0=0=0=0=0=0=0=0=false=NONE=false=false=false=switch:0=false
```

`tests/test_state_text.rs` contains a complete state. Its side conditions keep the
extra trailing `;`.
