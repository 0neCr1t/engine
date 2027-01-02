# Engine notes

Design decisions, approximations and known limits of the engine that are not
visible in the code. They cover singles unless a note says otherwise.
[doubles.md](doubles.md) does the same for doubles, and
[state-format.md](state-format.md) describes the state text.

## Turn and state

### Conditional tracking

The engine records the last used move and the damage received only if some
Pokémon in the state has a move that needs them. Upstream estimated the cost of
always tracking them at about 20 %.

`State::set_conditional_mechanics` sets both flags. The reader and the Python
binding call it. Code that builds a `State` in Rust, or gives a Pokémon a new
move, must call it too.

| Engine | Last used move | Damage received |
| --- | --- | --- |
| gen1 | Not tracked | Counter |
| gen2 | Encore, Fake Out, First Impression, Blood Moon, Gigaton Hammer | Counter, Mirror Coat, Metal Burst, Comeuppance, Focus Punch |
| gen3 | Encore, Fake Out | Counter, Mirror Coat, Focus Punch |
| gen4 and later | The gen2 list and Disable | Counter, Mirror Coat, Metal Burst, Comeuppance, Focus Punch, Avalanche |

From gen3, a tracked singles occupant that flinches before using its first
move records `LastUsedMove::Attempted`. Fake Out and First Impression read it
as an earlier attempt. Champions also disables those options after a flinched
first attempt. Encore and Disable treat the marker as an empty move record.
A switch resets the record for the incoming Pokémon.

Gen3 and later also record who came in during the turn, with the volatile
`NEWLYSWITCHED`. It needs no flag, because each such switch checks the state: a
doubles state always records it, and a singles state only if a Pokémon of either
side has Speed Boost, as its ability or base ability, or, from gen4, holds
Blazikenite. Other singles battles add no instructions.

In gen4 and later the damage record lasts one turn. It is cleared for every
position when a turn starts, not when a switch request pauses the turn or a
fainted Pokémon is replaced, so Counter still reaches the replacement of a
pivot user. Avalanche is not doubled against a target whose action this turn is
a switch.

### PP

Singles spends PP only when the move has fewer than 10 left, which avoids an
extra instruction on most turns. A move with 10 PP or more never loses any, so a
singles search cannot see PP stalling from a full move. In gen4 and later,
Transform always spends PP. A locked turn of Outrage and similar moves spends no
PP, as in Showdown. Doubles spends exact PP: see the "Pressure and move
PP" row in
[Multi-target moves, damage and protection](doubles.md#multi-target-moves-damage-and-protection).

### Reversible instructions

- `FormeChangeInstruction.name_change` and
  `ChangeAbilityInstruction.ability_change` hold the difference between two enum
  indices, not the new value. This makes them reversible without storing the old
  one.
- `TeamPreviewFaintIndex`, used by both BSS and VGC team previews, stores the
  previous species and HP and sets them to `NONE` and `0`. Reversing it restores
  the exact roster, including damaged reserves.
- `ChangePartialTrapLockInstruction` holds differences too. It packs the move slot
  in the high nibble and the uses in the low one, so that an instruction still
  takes six bytes in gen1.
- `reset_damage_dealt` adds instructions without changing the side, because it
  runs before they are applied.

### Turn order

- The normal order is switches, Terastallization and Mega Evolution, then moves.
  When Pursuit hits a switching foe, its user transforms first, Pursuit resolves,
  and then the foe switches.
  A pivot move asks for its switch after the damage that its own user takes from
  Rough Skin, Rocky Helmet or Life Orb. If the user faints, the foe still acts,
  the turn ends, and then the user's side chooses a replacement.
  A Pokémon that Pursuit knocks out while it leaves with a pivot move does not
  switch: the turn ends, and then its side chooses a replacement. Pursuit does not
  intercept Baton Pass or Shed Tail: it hits the replacement with its normal power.
  In singles, a move sees the action of its target as a switch only after the target
  has come in. This is why Stakeout does not act when Pursuit intercepts a switch.
- A Mega Evolution can change the order of its own turn. Before gen7, the moves
  keep the priority and Speed from before it. Gen7 takes both from the Pokémon
  that evolved, with its Speed right after its own Mega Evolution, so the weather
  it sets does not speed up the foe. Gen8, gen9 and Champions also read the foe's
  Speed again.
- From gen4, when both sides switch, the faster leaving Pokémon switches first,
  or the slower one under Trick Room, and its entry effects resolve before the
  other one switches. When both sides replace fainted Pokémon, both enter first,
  and their entry effects then run by switch-in priority and by the Speed of the
  entering Pokémon; only gen4 applies entry hazards as each one enters. A tie
  gives each order half of the probability.
- When both moves have the same priority and Speed, each order gets half of the
  probability. Resolving a move changes its `Choice`, so each order starts from
  its own copy.
- The second move is resolved once for each branch of the first one. Its results
  go to a separate list and only branches that are already there are merged. A
  branch that still waits for the second move can have the same instructions as a
  finished one, and merging them would run the second move twice.
- When both sides Mega Evolve with the same Speed, side two goes first. The
  engine does not branch on this tie.

### End of turn

- The end of turn runs once, when the engine finishes resolving a pair of
  actions. A switch request in the middle of the turn delays it until that switch.
  Replacing Pokémon after residual KOs completes the switches alone.
- Speed Boost does not raise the Speed of a Pokémon on the turn it comes in.
  A replacement that enters after the end of turn gets its first boost at the end
  of the next turn. In gen3 a Pokémon that replaces one knocked out by a move
  enters before the end of turn, so it does not boost on that turn either.
- In gen1 and gen2, poison, burn and Leech Seed are not part of it: see
  [Gen1 and gen2](#gen1-and-gen2).
- In gen2 the effects run in this order, the faster Pokémon first: Future Sight,
  weather, partial trapping with Perish Song, and Leftovers. Each Pokémon takes
  partial trapping and Perish Song together, before the other one.
- In gen3 Wish and then weather come first. After them each Pokémon, the faster
  one first, takes all its own effects: ability, item, Leech Seed, poison or burn,
  partial trapping, Taunt and Yawn. Future Sight and Perish Song close the turn.
  With the same Speed these effects alternate between the two Pokémon.
- Gen2 and gen3 use the effective Speed at the end of the turn. On a tie the
  Pokémon that acted first goes first in every effect, or the one that switched
  first if the phase was waiting for a replacement. The game picks the order at
  random for each effect. The engine resolves ties without additional branches.
- From gen4, singles takes a snapshot of effective Speed as the residual phase
  begins, with Trick Room in effect if it is still active. The faster Pokémon
  goes first within each residual order, and suborder resolves effects of the
  same Pokémon. Speed ties use the side that acted first, as in gen2 and gen3.
  In gen4 Wish precedes weather and most Pokémon effects share order 10.
  From gen5, weather precedes Future Sight and Wish. Recovery effects such as
  Leftovers precede Leech Seed and status damage, and status orbs follow them.
  Sitrus Berry is checked before and after the phase, and from gen7 also after
  the weather.
- In gen2 and gen3 a mid-turn KO cancels pending moves and delays the end of
  turn until all fainted actives have been replaced. The battle state records
  the interruption, including when a replacement faints to entry hazards. In
  gen3 a Pokémon that faints as it switches in also cancels the pending switch of
  the foe; gen2 completes it.

### Battle rules

- Sleep Clause is on in singles of gen1 to gen9 and off in `champions`, in `bss`
  and in every doubles state, as in the Flat Rules and Standard Doubles of
  Showdown. The state text does not name the format, so the formats that break
  this rule are not covered. The clause should be off in singles BSS of gen6 to
  gen9, in custom games and in gen4, gen5 and gen9 OU, which ban sleep moves
  instead. It should be on in Champions Random Battle and Draft, in random
  doubles, in Doubles OU of gen4 and gen5 and in other doubles formats that add
  Sleep Clause Mod.
- While the clause is on, a foe cannot put a Pokémon to sleep if another one on
  the same side is alive and asleep without having used Rest. This covers moves,
  Effect Spore and the end of Yawn. Yawn itself can still be used, and ends
  without effect.
- Gen1 and gen2 also prevent a second frozen Pokémon.
- The BSS preview has 60 options per side: 20 groups of three, with three
  possible leads each. The order of the reserves does not matter.
- `State::default()` gives side two's active Pokémon one more point of Speed.
  Many tests depend on this to have a fixed turn order.
- The Protect streak belongs to the Pokémon, but the state keeps it in the side
  conditions (per slot in doubles). It is reset at the end of a turn without a
  stalling move. From gen4, it is also reset when the replacement of a fainted
  Pokémon comes in, and in doubles when a Pokémon comes in after the turn for one
  that left with Emergency Exit, Wimp Out or Eject Pack; until then the state can
  still carry the old count.
- A `none` sent while the foe chooses a replacement, or the Pokémon that comes
  in after Baton Pass or a pivot move, does not spend a recharge.

## Damage and hits

### Damage rolls and branches

- A hit deals the average roll, `trunc(max * 0.925)`.
- From gen2, with `branch_on_damage`, a hit whose rolls may or may not knock the
  target out splits in two: a knockout for exactly the remaining HP, and the
  average of the rolls that do not knock out. The knockout chance is
  `(1 - crit) * ko_rolls / 16 + crit`, because every critical hit counts as a
  knockout.
- If no normal roll can knock out, the branches are average and critical damage.
- Gen1 always branches on the critical hit, unless normal damage already knocks
  the target out or the move deals fixed damage.

### Early-generation accuracy and stats

- Gen1 and gen2 apply their separate accuracy and evasion multipliers on a
  256-point scale when either stage is active. Gen1 floors after each multiplier.
  Gen2 floors after both and treats a threshold of 255 as guaranteed. With
  neutral stages, both continue using the move's percentage directly.
- Gen3 applies the two stage ratios separately. Compound Eyes and Hustle then
  modify integer thresholds with Showdown's fixed-point rounding. Its accuracy
  roll is an integer from 0 to 99, so the hit probability uses the ceiling of
  a fractional threshold.
- Moves with guaranteed accuracy and the first turn of charging moves bypass
  stages. Double Team and Minimize give one evasion stage in gen1 through gen3.
  Sweet Scent lowers evasion one stage in gen2 and gen3.
- Boosted stats in gen1 and gen2 use wide intermediates and cap at 999. In gen1,
  Showdown can recalculate a stat above 999 after a drop. The engine still caps
  that value because its state stores stages and does not store the previously
  calculated stat. Gen1 shortens a raise by one stage when the current stat,
  including any active burn or paralysis penalty, is already capped. Gen2 skips
  a raise at the cap, and Belly Drum checks Attack before each two-stage increment.
- Screens double Defense or Special Defense before damage in gen1 and gen2.
  Gen2 also modifies the relevant stats for Thick Club, Light Ball and Metal
  Powder. When either damage stat reaches 256, both are divided by four and
  reduced to eight bits, with a minimum of one.
- Gen2 high-critical-hit moves add two stages and Focus Energy adds one. The
  critical thresholds are 17, 32, 64, 85 and 128 out of 256. A critical hit
  doubles the base damage before applying the minimum of one and adding two.

### Multi-hit moves

The number of hits is fixed instead of branching:

| Move | Hits |
| --- | --- |
| Two to five hits | 3. In gen4 and later, 5 with Skill Link and 4 with Loaded Dice. The real average is about 3.2. |
| Triple Axel | 3. The gen1 and gen2 engines use 1. |
| Population Bomb | 6, or 9 when Wide Lens is active. The gen1 and gen2 engines use 1. |

Accuracy is checked once per move, not once per hit. `Choice::multi_accuracy`
only excludes moves from the minimum power of Terastallized moves.

### Accuracy in gen4 and later

The shared hit check combines accuracy and evasion into one stage from gen5,
clamped to ±6. Showdown applies fixed-point modifiers before truncating the
stage-adjusted threshold. Gen4 applies each stage separately, then runs the
modifiers. A fractional gen4 threshold passes on each integer roll below it.
Wide Lens uses a floating-point multiplier of 1.1 in gen4 and 4505/4096 in
the fixed-point modifier chain from gen5. OHKO moves skip both stages and
modifiers.
Minimize makes the eligible moves bypass the accuracy roll from gen6.

Unaware on the user ignores evasion, and Unaware on the target ignores
accuracy. Keen Eye ignores evasion from gen6, and Illuminate and Mind's Eye
do so from gen9. Foresight and Miracle Eye cancel only positive evasion.
Defog clears field effects through Substitute. Its evasion drop passes
Substitute only with active Infiltrator from gen6.
See the [Showdown sources](showdown-sources.md) for generation overrides.

Gen4 and later store Showdown's `accuracy: true` as positive infinity in
`MOVES`. The table retains numeric accuracy for moves such as Tackle and for
Roar and Whirlwind before gen6. The turn engine also bypasses the accuracy roll
on the first charging turn, with No Guard, with the appropriate weather for
Blizzard, Hurricane and Thunder, and for Poison-type users of Toxic from gen6.
Hustle and Wonder Skin leave guaranteed accuracy intact. Absorption preserves
the move's accuracy, including Hustle on physical moves, in gen4. From gen5 it
bypasses the roll because Showdown runs the `TryHit` event first.

### Lethal hits

Survival effects check the incoming damage against the target's current HP.
From gen5, a lethal hit checks Endure first, then effective Sturdy at full HP,
then an active Focus Sash at full HP. Focus Sash is consumed before applying
the reduced damage, including a hit that deals 0 HP to Shedinja. Gen4 prepares
Focus Sash at full HP and consumes it after the move if any hit needed it.
The gen3 damage path applies Endure to lethal hits. Sturdy's immunity to
one-hit knockout moves depends on support for those moves.

### Unburden

In gen4 and later, held-item loss records Unburden as a reversible volatile.
The Speed multiplier requires an empty item slot and an effective Unburden
ability. Gaining an item pauses the multiplier. An ability-ending effect or a
switch clears the volatile. Focus Sash follows the consumption timing described
above. Terrain Seeds are consumed when their holder enters matching terrain or
when matching terrain starts, including at the stat cap. On a doubles switch,
Neutralizing Gas ends before the outgoing Pokémon's boosts are cleared, so its
own Terrain Seed can activate without passing its boost to the replacement.

### Shields and type immunity

From gen7 a shield stops a move before type immunity is checked, so a contact
move that would have no effect still takes the effect of Spiky Shield and
similar moves. In gen6 and earlier the immunity comes first and the attacker is
not punished. A move with crash damage takes the effect of the shield, then the
crash. Psychic Terrain stops a priority move before any shield does.

A contact move that fails before it reaches the shield is not punished: Sucker
Punch, Steel Roller, Counter and Comeuppance when their condition is not met,
and Fire or Water moves that extreme weather cancels. Doubles still punish a
Sucker Punch that fails.

Singles ignore Quick Guard, Wide Guard, Crafty Shield and Mat Block: the side
condition is set, blocks nothing and is never removed. Doubles implement them.

In Champions, Unseen Fist and Piercing Drill let a contact move through Protect
and the other shields, and that hit deals a quarter of its damage, applied to the
finished damage as in Showdown. Without a shield the damage is unchanged.
Because singles ignore the guards, a move that Showdown would cut to a quarter
against Quick Guard, Wide Guard or Mat Block deals full damage there.

### Defense stat selection

Psyshock, Psystrike and Secret Sword select the Defense stat inside the damage
calculation. Do not emulate this by scaling base power with the Defense to
Special Defense ratio: later Special Defense modifiers, such as sandstorm on Rock
types, would change the damage.

### Secondary effects

- A multi-hit move rolls its secondary effects once, not once per hit. Upstream
  chose this for speed.
- From gen2, Tri Attack rolls paralysis, burn and freeze as three separate 6.67 %
  effects. The game rolls 20 % once and then picks the status. The engine gives
  18.7 % in total, with paralysis slightly more likely than burn, and burn than
  freeze.
- Dire Claw uses three chained effects of 16.67, 20 and 25 % so that each status
  has the same total chance. Champions uses 10, 11.125 and 12.25 %. When the
  target is immune to one status, the others become too likely.
- Sheer Force applies to physical and special moves with a secondary effect, as
  `sheer_force_eligible` defines: a move with `secondaries`, Dire Claw, whose
  effects are added when it runs, and Psychic Noise, Salt Cure and Throat Chop,
  whose secondary effect is a volatile. Status moves and the other volatiles of
  attacks, such as Bide or partial trapping, are not secondary effects.

### Move approximations

Power Split, Guard Split and Speed Swap need to retain the original stats across
turns so a switch can restore them. Forest's Curse and Trick-or-Treat need a
third type. Conversion 2 needs the effective type of the target's last used
move, which can differ from its listed type after effects such as Liquid Voice.
The [doubles mechanics matrix](doubles.md#mechanics-matrix) tracks these deferred
moves. Psych Up copies modeled critical-hit volatiles. The state has no G-Max
Chi Strike stack count or Laser Focus duration.

- Confusion from Axe Kick lasts two to five attempts to move, like any other. In
  the game it lasts three to five. The state counts the attempts but not the
  cause, so the second attempt can end it too early.
- Outrage and similar moves always last three turns. The game picks two or three.
- The `LOCKEDMOVE` volatile alone holds the user to such a move: the options
  offer only that move and no switch, and no move flag changes. With two of these
  moves in the set, the one that started the lock is recorded as the last used
  move. The lock ends at once when the user cannot move or misses, when the
  target is immune or an ability nullifies the move, and from gen5 when a shield
  stops it. A user that ends the turn asleep also loses it. Confusion follows
  only if the third turn was reached.
  Showdown ends a stopped lock, and confuses, at the end of the turn.
- Raging Bull doubles its power against Reflect or Aurora Veil instead of
  ignoring them, and removes the screens after the hit. In singles the result is
  right for a normal hit. Critical hits and users with Infiltrator already ignore
  screens, so they deal double damage by mistake.
- Last Respects and Supreme Overlord count the Pokémon that have `0` HP and a
  species other than `NONE`. They do not count unselected team-preview slots or
  a Pokémon that was revived, while Showdown counts every faint. Last Respects
  counts at each use. Supreme Overlord counts when the ability starts and keeps
  that number in the [`FALLEN` volatiles](doubles.md#state-text). A suppressed
  start records zero. Singles and doubles recalculate the count when
  Neutralizing Gas ends and the ability starts again.
- In singles the state stores the user of a delayed strike but not its move. The
  strike lands as Doom Desire when the user knows Doom Desire and not Future
  Sight, and as Future Sight otherwise. A user that knows both, or that called
  the move with another move, can therefore land the wrong one.
- Light Metal halves the weight in hectograms and truncates it, as Showdown does.
- Grassy Glide gets +1 priority in Grassy Terrain even if the user is not
  grounded. Doubles requires a grounded user.

### Known issue: dragging moves

From gen3, if the first Pokémon to move uses a move that drags the foe out, such
as Dragon Tail, the second one loses its turn even when that move misses. Doubles
handles this correctly.

### Move data and behavior in code

`MOVES` does not describe every move completely. Rest and Shed Tail, for example,
act in `choice_special_effect`. For a switch, `Choice.move_id` has no meaning and
`Choice.switch_id` names the Pokémon that comes in.

`apply_gen1_to_gen3_modifiers` changes values of gen1 to gen3 after the table is
built, and building the table panics if it inserts a move twice.
`tests/test_move_data.rs` compares base power, accuracy, priority, drain, recoil,
flags, boosts, status and secondary effects of every move of gen1 to gen3 with
the fixtures `tests/fixtures/gen1_move_data.txt` to `gen3_move_data.txt`, and
lists each accepted difference. A move that never misses, `true` in the fixtures,
has infinite accuracy in the table if it aims at the opponent. Other such moves
may use 100. The fixtures hold Pokémon Showdown data, distributed under its
[MIT license](../data/showdown-license.txt). Do not edit them by hand: run
`node build` in a checkout of commit
`7aa073fb2e466ad984fa24619312f87e42543a46`, and then
`node scripts/generate-move-data.mjs /path/to/pokemon-showdown` from the root of
this repository.

## Abilities and items

These notes apply to gen4 and later unless they name another generation.

- **Ability suppression:** Gastro Acid and an active Neutralizing Gas suppress
  every ability that does not have the `cantsuppress` flag, and
  `effective_ability_focused` answers it for singles and doubles. In singles a
  move that makes the gas holder faint still ignores the target's ability for its
  damage and stat changes. When the gas leaves, the foe's entry ability runs
  again, except Intrepid Sword and Dauntless Shield from gen9 and Embody Aspect,
  which act once and the state does not record it. A restarted Slow Start counts
  from its switch-in value, so it lasts one turn longer than in Showdown. A
  holder that faints from residual damage restarts the foe's ability after the
  last residual.
  **Not covered in singles:** a Trace holder does not copy after the gas leaves;
  Truant does not restart, so a pending rest is still taken and a holder that has
  already moved does not rest on the next turn (related to #640); a status that
  the restored ability would cure, such as paralysis on Limber, stays; recoil
  that knocks out the gas holder ends the suppression before the secondary effect
  of Flare Blitz or Volt Tackle; Ability Shield does not exist (#213); moves that
  Gorilla Tactics already disabled stay disabled; and effective Speed (#113),
  trapping abilities (#403) and boosts kept in a volatile status such as Flash
  Fire or Protosynthesis (#217) are not suppressed.
- **Shed Skin** always cures in singles, starting in gen3. The game cures one
  time in three. Singles schedules the cure after poison and burn damage so the
  holder still takes that damage.
- **Disguise and Ice Face** flag the move before it lands. The first hit that
  reaches the holder deals no damage and changes its forme, and the other effects
  of the move still apply. A miss, an immunity, Protect or a Substitute leaves
  them intact. Unlike the game, the delayed hit of Future Sight and Doom Desire
  and the confusion self-hit ignore Disguise.
- **Reactions to a damaging hit** are secondary effects that the engine adds to
  the move. Abilities, Absorb Bulb and Cell Battery skip status moves, which
  include absorbed hits and a failed Fake Out or First Impression. A hit that
  Disguise or Ice Face blocks keeps its category and still sets them off.
- **Foe boost copies in doubles:** phase resolution replays actual boost
  instructions to collect the positive stages visible to each opposing holder.
  The replay tracks each holder by roster index as focused slots change.
  Direct stage assignments such as Haze and Transform become ordinary boost
  instructions after the copy check. The copied stages are appended after the
  phase is scanned, so they cannot trigger another copy from that phase.
  At entry, Costar reads its partner's stages before Opportunist applies copies
  from the same entry phase.
- **Toxic Debris** sets no spikes when a Substitute takes the hit.
- **Field and foe-side moves:** `MoveTarget` does not separate the foe from the
  field or the foe's side. `Choice::aims_at_opponent` lists the moves that
  Showdown targets at `all` or `foeSide`. In singles, gen3 included, the ability
  of the foe does not react to them, except Magic Bounce. Add a new field or
  foe-side move to that list. Perish Song, Flower Shield and Teatime stay out.
- **Magic Bounce:** the holder uses the base move with the original user as
  its target. The original move pays the action's PP and records the last
  move. A reflected Disable targets a Pokémon that has already acted, so its
  duration starts at five turns. A reflected Parting Shot pivots the holder,
  and in gen6 it can pivot even if the target's stats did not change.
- **Mold Breaker:** `mold_breaker_ignores` lists the abilities it ignores, from
  Bulbapedia. Dark Aura and Fairy Aura are on it only in gen6 and gen7.
- **Berries:** a move that inflicts a status uses up Lum Berry, or Chesto Berry
  for sleep, at once. The engine checks the other cases before the holder moves
  and at the end of the turn. From gen4, fatigue from a rampage checks Lum Berry
  when the lock ends. This happens after the final move from gen5 and during
  residuals in gen4. In gen3 the engine checks berries only at the end of the
  turn, so a Pokémon that wakes up or thaws during the turn keeps its berry.
- **Taunt and Encore**, from gen5, count the moves that the Pokémon tries to use
  and end on the third. The game ends them at the end of a turn.
- **Choice lock:** the `disabled` flags of the other moves hold it, and they
  follow the held item. A Choice item that leaves its holder enables them,
  unless Gorilla Tactics also holds them; a rampage does not use the flags. A
  new Choice item locks the next move, but gen3 and gen4 keep an existing lock
  and lock a Trick or Thief user that receives one into that move. During
  Embargo the flags stay and the options ignore them. The engine has no Fling in
  singles.
- **Later abilities and items:** gen3 loads state text that names one it does not
  have, such as Dry Skin, Choice Specs or Focus Sash, and gives it no effect.
- **Truant:** the `TRUANT` volatile means that the holder loafs on its next
  attempt to move. From gen5 it starts with any move that the holder tries, also
  one that misses, hits an immunity, or is stopped by full paralysis or a flinch,
  but not with a turn lost to sleep or freeze; a recharge move that hits leaves
  only `MUSTRECHARGE`. In gen3 and gen4 singles it switches at the end of each
  turn, also while the holder sleeps or is frozen: gen3 also gives it to a holder
  that comes in, and gen4 does not give it at the end of the turn in which the
  holder comes in or transforms. A loaf in gen3 or gen4 singles still counts down
  sleep and rolls to thaw, because the game checks sleep and freeze first. From
  gen5, and in doubles, the engine checks Truant before them (#639). While Gastro
  Acid or Neutralizing Gas suppresses the ability in singles, it does not start
  and a pending rest is not taken; in doubles it still starts from gen5 with a
  move that deals damage (#640).

## Gen1 and gen2

Both:

- A Pokémon takes poison, burn and Leech Seed damage right after its own action,
  also when it could not move or had to recharge. It takes none if its action
  knocks the foe out. If the damage knocks it out, the foe loses its pending move;
  in gen1, also its pending switch.
- A Pokémon that switches in takes only the poison or burn damage, before the foe
  acts. A Pokémon that replaces a fainted one or is dragged in takes none.
- `none` counts as an action, because it is the recharge turn or, in gen1, the turn
  that a trapped Pokémon loses, except while the foe chooses a replacement or a
  Baton Pass recipient.

Gen1:

- `special_attack` holds the Special stat.
- A Pokémon loses the turn on which it wakes up. Rest therefore sets two turns of
  sleep, and any other sleep lasts one to seven turns, each equally likely.
- A frozen Pokémon never thaws by itself.
- A Substitute stops only the status moves that poison, confuse or lower stats.
  Paralysis, sleep and Leech Seed reach the Pokémon behind it. The engine follows
  the code of Showdown, whose comment also lists Leech Seed as blocked.
- A hit that breaks a Substitute ends the move: no faint from Explosion or
  Self-Destruct, recharge, recoil, drain or further hits. A secondary confusion is
  the only effect that passes a Substitute, and only while it survives.
- A confused Pokémon behind a Substitute never loses HP to its own hit. The
  damage goes to the Substitute of the foe and is dropped if the foe has none.
- Counter returns twice the last damage of the battle, from either side and also
  from an earlier turn, if the last move that the foe used is Normal or Fighting,
  has power and is not Counter, and the foe does not choose Counter in this turn.
  It goes through the normal damage path, so a Substitute takes it and it can
  miss. The side that dealt the damage keeps it in `damage_dealt.damage`, and
  the other side holds 0. `damage_dealt.move_category` is `Physical` when the
  last used move of the side can be countered and `Status` otherwise. A confusion
  self-hit counts. A miss, or using a move that is not in the skip list of
  Showdown, clears the damage. Recoil, residual damage, the faint from Explosion
  and the cost of Substitute are not recorded, and neither is the 1 HP that
  Showdown records for a crash. The state text does not keep these fields, so a
  side of a state that was read or built has no move to counter until it uses one.
- After the foe used Counter and then cannot act, Showdown lets Counter succeed.
  The engine does not.
- The recharge turn is skipped when the move knocks the target out. A trapping
  move of the foe cancels it too, even when it misses. If a faster trapping move
  misses, the Pokémon that was going to recharge uses Hyper Beam again in that
  turn and spends its PP.
- If the foe faints before the Pokémon that has to recharge acts, for example
  from poison after its own move, the recharge waits for the next turn, unless a
  flinch had already cancelled it.
- A forced move with 0 PP ends with 63 PP. This happens to a repeated Hyper Beam
  and to a trapping move whose target switches out.
- A secondary paralysis does not affect a target that shares the move's type.
- Raising Attack while burned, or Speed while paralyzed, cancels the stat drop.
  The volatiles `GEN1BURNNULLIFY` and `GEN1PARALYSISNULLIFY` record it.
- Bind, Clamp, Fire Spin and Wrap last two to five uses in total, with chances of
  3/8, 3/8, 1/8 and 1/8. The user can only repeat the move or switch, and it
  repeats the move even when the caller sends another one. The repeated uses do
  not miss, spend PP or change their damage. The target loses its action but can
  switch, and then the move has to hit the new target like a first use. A target
  that is charging a move or using Thrash or Petal Dance cannot switch. Bind and
  Wrap hold a Ghost without damaging it.
- `PartialTrapLock` stores the move, the uses and the damage on the user's side.
  `PARTIALLYTRAPPED` marks the target. Both end together, at the latest when the
  turn ends. The engine counts the uses and draws the end after each one, so a
  search does not know the length in advance. In Showdown the players only find
  out that the trap ended when they choose their next action; here it already
  shows in the options.
- The only move option of a trapped Pokémon is `none`, with two exceptions. An
  asleep one keeps its moves, because choosing one is what counts the sleep turn.
  One that is charging a move, such as Solar Beam, only has that move: it does not
  use it while trapped and keeps the charge.
- `PARTIALLYTRAPPED` without a lock on the other side, as in older state text,
  cancels the action of that turn and ends with it.
- Seismic Toss, Night Shade and Super Fang deal fixed damage in
  `calculate_damage`, so type effectiveness and screens do not change it. A
  Substitute takes it first, and Super Fang still halves the HP of the Pokémon
  behind the Substitute.

Gen2:

- The user of Baton Pass takes no poison, burn or Leech Seed damage that turn,
  except when Sleep Talk calls the move. With no reserves left, the engine also
  spares an awake user that flinches or cannot move.
- If that damage knocks out a user that Sleep Talk made use Baton Pass, a normal
  replacement comes in instead of the recipient.
- If the foe recharges while the first Pokémon uses Baton Pass, the foe takes its
  damage before the recipient comes in, so Leech Seed heals the user of the move.
- A second Protect in a row always fails.
- Roar and Whirlwind fail unless the foe has already acted, also when Sleep Talk
  calls them.
- The state does not record who used Mean Look or Spider Web. The target stays
  trapped until the foe's active Pokémon leaves the field other than by Baton
  Pass, which hands the trap on as in Showdown.
- Against a Substitute, draining moves fail, recoil is 1 HP and trapping moves do
  not trap. Swagger raises the Attack of the Pokémon behind it without
  confusing it.
- Counter and Mirror Coat check accuracy and type immunity, hit the Substitute of
  the foe and fail when their own Substitute took the damage.
- The confusion self-hit is a typeless physical hit of 40 power without critical
  hit or damage roll. Stat stages, burn, Reflect, Thick Club, Metal Powder and the
  stat rollover apply.

## Evaluation

- A burn costs more for each physical move, and half as much when Special Attack
  is higher than Attack. It counts as an advantage with Guts or Marvel Scale, and
  with Quick Feet from gen4.
- The score of a living Pokémon cannot go below zero before the bonus for being
  alive. Otherwise, a weak Pokémon would be worth more to the foe alive.
- In gen3, a move with 10 PP or less costs `30 - 3 * pp`. Gen4 and later have no
  PP term.

## Expectiminimax

- A finished battle scores `±(10000 + 100 * turns) + evaluation / 100`, where
  `turns` is the search depth minus the turns played. The sign is the one of
  `State::battle_is_over`.
- The evaluation of a legal state stays within ±5000. A win therefore beats, and
  a loss trails, every ongoing battle, and a faster win or a slower loss beats
  any difference in evaluation. The evaluation only orders results reached at
  the same turn, such as the damage dealt before an unavoidable loss.
- A switch request in the middle of a turn, such as the one of U-turn or Eject
  Button, uses up no level. The search always resolves it, also at the horizon, so
  every position is scored with the turn finished, and a win after a pivot scores
  like any other win of that turn. This also covers replacements with residuals
  pending in gen2 and gen3 and the switch of Emergency Exit in doubles.
- The replacement of a Pokémon after the turn uses up a level of its own but does not
  count as a turn: it does not lower the score of a win or raise the one of a loss.
  At the horizon the fainted Pokémon is scored without its replacement. A pivot
  user that faints before it switches counts as fainted here.
- The scores are averaged over the branches of a turn, so one percent of chance
  to win or lose is worth about 100 points, the HP of one Pokémon. Larger
  constants would make the search give up any material to avoid a remote loss.

## MCTS

- The score of a node is `1 / (1 + exp(-0.0125 * x))`, where `x` is the change in
  evaluation since the root. A lead of 200 points gives 0.92.
- The single-threaded version adds scores in `f64` and narrows them only in the
  result. From a total of about 4 million, an `f32` would round each addition by
  up to 0.25 and bias the average of long searches. The threaded version adds
  integers scaled by 400.
- `perform_mcts_with_seed` and `perform_mcts_shared_tree_with_seed` take an
  optional seed. With one thread, the same seed, state and number of iterations
  repeat the result. A timed search runs a varying number of iterations, and with
  several threads the seed fixes the random stream of each thread but not how
  they interleave.
- The single-threaded version keeps every node in one `Vec`, with the root first,
  and refers to nodes by index. The child map gives the range of indices of each
  expanded pair of moves. Nodes are only added during a search, so an index stays
  valid until it ends.
- Both versions record the path from the root to the leaf in a list instead of
  using recursion, so a long forced line does not use up the stack.
- In the threaded version the child map uses the memory address of the parent node
  as its key, so nodes must never move. This is why the children are stored in an
  `Arc<[Node]>` and never in a `Vec` that can grow.
- In the threaded version the root and the child map own every node until the
  search ends, which keeps the raw pointers valid. No branch may be removed or
  replaced during a search.
- `cargo +nightly miri test --lib mcts::tests`, with the features of one build,
  checks a short single-threaded search. Miri also found no problem in the threaded
  version, in short timed searches of one singles state with two threads.
- Two threads can expand the same pair of moves. `entry().or_insert()` keeps the
  first result, and both threads use it.
- Both versions stop with an explicit panic when the engine gives a pair of actions
  no branch with a positive probability. That breaks the rule that the branches
  add up to 100 %, so it is a bug of the engine and not a result to search.
- Every virtual loss must be undone, also when a node is not expanded because the
  battle is over or neither side can act.

## Held item representation

The shared gen4 through gen9 and Champions engines store each item ID in two
byte-aligned bytes. Both singles and doubles need more than 256 IDs to load
every Champions item. This keeps `Instruction` at two machine words.

Light Clay extends Reflect, Light Screen and Aurora Veil to eight turns.
Damp Rock, Heat Rock, Icy Rock and Smooth Rock extend their matching weather
to eight turns. Terrain Extender extends each terrain from gen7 onward.
The setter must hold the active item. Permanent weather from entry abilities
in gen4 and gen5 stays permanent. Scope Lens raises the critical-hit stage by
one, with the odds for the selected generation.

The engine can load every Champions item. The held effects of Big Root,
Binding Band, Bright Powder, Focus Band, King's Rock, Leek, Leppa Berry,
Metronome, Oran Berry, Persim Berry and Zoom Lens remain unmodeled. Singles
also loads Eject Button, Mental Herb, Mirror Herb, Quick Claw and Red Card,
whose held effects run in doubles. Ability Shield and Safety Goggles also load
in singles, where the ability-changing moves and Magic Powder check them. The
doubles Fling table covers the power
of these items. The newly supported Fling powers do not include the additional
on-hit effects of King's Rock, Leppa Berry, Oran Berry and Persim Berry.
