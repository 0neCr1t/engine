# Compare the outcomes of each decision with an exact enumeration of Showdown

## Status

Accepted

## Date

2026-12-30

## Context

The parity comparator (issue #632) must say where the engine differs from
Pokémon Showdown in a battle, without false differences and without hiding real
ones. The two programs do not work in the same way:

- Showdown plays a turn once and takes each random result from a generator. The
  engine returns every branch of the turn with its probability.
- Showdown rolls 16 damage values. The engine uses one value for each hit.
- The engine does not store everything that Showdown stores, and keeps values
  that nothing reads any more.
- One engine bug appears in thousands of decisions, with different species,
  numbers and moves.

## Decision

### Path of the battle

Showdown alone chooses and plays the decisions. The seeds of the choice, of the
turn and of the comparison are separate, so the path depends only on the battles
file, the Showdown commit and the comparator's choice rules, never on the engine
or on the leaf budget. The engine starts every decision from the state of
Showdown converted to state text, so an error does not accumulate and each
decision can be reproduced alone. `pathDigest` also includes the converted state
text.

### Enumeration

`enumerate` plays the same decision again from a copy of the battle and replaces
the generator with `TreeRandom`, which records each random call and its chances.
It explores the most probable leaves first, until no leaf reaches
`NEGLIGIBLE_LEAF` or the leaf budget is used. The probability that is left is the
unexplored mass, and it is reported.

A random call that the comparator does not know throws an error, which is
reported as a comparator error. It is never sampled.

### Damage

The engine is asked twice:

- **Average view**: no critical hits. Every outcome is compared.
- **Full view**: with critical hits. It is asked when a leaf has a hit or uses an
  attack, also when Showdown has no critical hit or the target is immune, because
  the engine could add one. It is also asked when some probability is not explored,
  because an attack may only be used there.

In both views the damage of a hit in Showdown is `trunc(highest roll * 0.925)`,
the value that the engine uses. The hits of Beat Up before the last one use the
mean of the 16 rolls, because the engine does it there. HP has no tolerance.

In the full view the engine divides a normal hit that faints its target only with
some rolls. `splitRolls` does the same with the leaf: one part faints and the
other has the mean of the rolls that the engine takes as survival. `rollDamage`
runs the damage formula of Showdown once for each roll, because the same type
bonus, the effectiveness and the roundings come after the roll. The share that
faints counts those 16 values, against the HP of the Substitute when it takes the
hit. A hit whose 16 values are enough always faints in the full view, also when
the average value is not. So a wrong share of the engine is reported as
`faint by the damage roll`. The engine scales the highest roll instead. When it
takes no roll as survival, the leaf has the mean of Showdown. The later hits of
a move on the same target repeat the first one, as in the engine.

### Comparison

The two results are state text. `stateFields` splits it into named fields, and
two outcomes are equal when all their fields are equal.

The converter uses the format's move data for the last selected target. It
carries the previous target through Struggle, as `execute_ready_move` does.
Instruct can still repeat the previous move in the engine when Showdown rejects
it after Struggle. The resulting differences remain visible.

- **Options**: the legal options of each player are compared as sets.
- **Outcomes**: every leaf of Showdown needs an equal engine branch. If there is
  none, the difference with the nearest branch is reported. `nearest` counts each
  field of a Pokémon once, gives more weight to another active Pokémon, to
  another species and to a faint, and decides ties by HP. The probability only
  decides between equal distances. An effect that is missing or extra hides its
  own counters and no others. A branch where the battle ends is the nearest one
  of a leaf where it goes on only when all of them end.
- **Probabilities**: leaves and branches that are equal form a class. The engine
  must give a class at least the probability of Showdown and at most that
  probability plus the unexplored mass, with a tolerance of
  `PROBABILITY_TOLERANCE`.

Leaves with equal fields are one leaf, and branches with equal fields one branch.

After an outcome divergence the probabilities are still checked. `compareView`
pairs each leaf without a branch with its nearest branch and compares the mass of
the pairs, so the same wrong HP in every branch does not hide a wrong accuracy. A
branch that is almost as near as the nearest one is a rival and joins the same
class. The pairing proves nothing when a class mixes several leaves with several
branches, when a class with a wrong mass is not one leaf with one branch, or when
the missing mass may be in an extra branch. The check then counts as inconclusive
and only reports what is still wrong when the fields that differ are ignored in
every outcome. When two outcomes have the same wrong HP and the engine exchanges
their probabilities, the state alone cannot tell which one is wrong: the report
can name the other one.

An inconclusive check does not prove that a known probability divergence is
solved. `inconclusiveDecisions` lists those decisions, and their `probability:`
signatures are not resolved and stay in the baseline. The baseline does not store
the view of a signature, so an inconclusive check of one view also keeps the
signatures of the other one. If the engine solves such a divergence and it comes
back later in the same decision, the run does not fail for it.

### Failures of the engine and of the comparator

A panic, crash or timeout of the engine and a state that it does not restore are
divergences. An error of Showdown or of the conversion is a comparator error,
which makes the run fail. An error message of the engine can be either, and
`isOurError` decides by its text:

- An item, ability, move or species that the engine does not define is a
  divergence when Showdown has that name, and a comparator error when it does not.
- An action that the engine reads but refuses, such as a slot that cannot Mega
  Evolve, is a divergence.
- Any other error in the state or in the action is a comparator error. A new
  message of the engine for a refused action also is, until it is added to
  `REFUSED_ACTION`.
- The bridge gives the same `invalid target` message for a target that the engine
  refuses and for one that `choices.ts` writes badly. The second would be read as
  a refused action, and so as a divergence.

A name that the engine defines but that `convert.ts` writes in the wrong field
does not fail: it appears as an outcome.

Comparator errors use `<battle>#<decision>: <message>` once a decision has
started. The prefix is a case for `reproduce --case`. Errors without a decision
use `<battle>: <message>`.

A decision whose branches multiply can keep the engine busy for minutes. A limit
on time would depend on the load of the machine, so the bridge counts the memory
allocations of the engine and stops at 150,000, which is the same for every run.
The largest decision of the fixed suite needs about 81,000. The time limit of 120
seconds remains only for a call that never ends.

### State that the engine cannot represent

The engine has no place for some state of Showdown, for example Wonder Room,
Gravity, Fairy Lock, a third type, a pending Revival Blessing or a lock into a
move that the Pokémon does not have. `unrepresented` finds it with a
general rule: every field, side, slot and Pokémon effect that `convert.ts` does
not convert. When a decision starts with one, or creates it, its differences and
refused actions are replaced by
`engine-error: state: <element> is not represented`. The original signatures stay
in `detail.instead`, and the decision counts as not compared. A panic, a crash, a
timeout, a state that is not restored and a name that the engine does not define
keep their own signature. A decision without divergences is not reported.

This has a cost: an independent regression in one of those decisions is only
visible in `detail.instead`. When the `is not represented` signature is already
known, the run does not fail for it.

State that only one move or ability reads, such as the hits counted by Rage Fist,
is not in that list. The divergence already names the move that reads it.

### Collapse of random calls

Many random calls cannot change the result. Exploring them would use the whole
budget. Each collapse is checked by `collapse.test.ts`, which compares the
collapsed tree with the full one in decisions built for it and in battles of the
fixed suite.

| Random call | What is explored | When it could be wrong |
| --- | --- | --- |
| Order of effects with the same speed | One order, unless one of them changes what another touches, two results differ or something is shared, as a faint or a switch | Two effects that interact without writing anything to the log |
| Order of the handlers of a numeric event | One order | A rounding that depends on the order |
| Speed tie between moves | Who goes first; a tie behind an action that Showdown will sort again is skipped | A sort that Showdown does not repeat |
| Target of a spread move, or a target that is chosen again later | One target | A move that reads the first choice |
| Duration of sleep, confusion and rampage | At each turn, whether it ends now, with its conditional chance | Nothing: it is the same distribution, resolved later |

### Normalizations

Each one makes a difference invisible. This table says which errors of the
engine it can hide.

| Normalization | Reason | What it can hide |
| --- | --- | --- |
| One value for the 16 rolls | Design of the engine | The value of the engine is 2 or 3 HP from the mean of the rolls in a strong hit; wrong rolls other than the highest |
| Moves of 2 to 5 hits always hit 3 times, or 4 with Loaded Dice; Population Bomb 6, or 9 with Wide Lens | The engine uses one number of hits | The distribution of the number of hits, and what happens only with another number |
| One accuracy check for a move with several hits | Same | The chance of missing a later hit |
| The HP of a target that survives by roll is the mean that the engine calculates | Design of the engine | A wrong mean of the surviving rolls that comes from its rounding |
| `faint by the damage roll` is not reported in a decision with a wrong HP | A wrong damage also changes the rolls that faint | A wrong share of the rolls in that decision |
| A fainted Pokémon only compares HP, item, base ability, Mega Evolution and side effects | Its other values are never read | Values left in a fainted Pokémon, if a new mechanic reads them |
| The two states have a winner: only the Pokémon are compared, and not the slots, sides, weather, terrain or rooms | The battle is over | Nothing that can be played |
| Only one state has a winner: only who survives is compared | The end of the turn runs on one side only | Another error of the same outcome |
| `lastUsed` only when some move, volatile or lock present reads it | Nobody reads it otherwise | A new move that reads it and is not in `HISTORY_MOVES` |
| `lastTarget` only with Instruct and after a move that can take a selected target | `instructed_choice` passes the stored target to move execution. No-target moves resolve without it, including a self-targeted move selected by Encore. | A reader other than Instruct, or a move that gains a selectable target beyond its dex data. The previous target is compared after Struggle when its stored move can take one. |
| `UNBURDEN` while the holder has its own Mega Stone | The dex's `onTakeItem` checks the holder's original form through Transform. The engine treats Mega Stones as permanent, excludes them from Fling and keeps them through Mega Evolution. Unburden needs an empty item slot to affect Speed, and switching clears the volatile. | An inert volatile from a failed removal. With a removable item the volatile is compared: loss under Neutralizing Gas can leave it active once the gas leaves. |
| The disable flag on a `NONE` move in the original Transform snapshot | A `NONE` slot cannot be selected. `restore_transform` restores enabled moves. | A stray flag on an empty original slot. An occupied slot's flag is compared. |
| `protectStreak` of a Pokémon that entered in a paused turn | The engine writes 0 before anybody reads it | An error if the engine stops writing it |
| `moveLock` during a rampage | `LOCKEDMOVE` already locks the move | A wrong lock flag; its effect still appears in the options |
| `TRAPPED` together with `NORETREAT` | The engine reads `NORETREAT` first | A trap that should remain without No Retreat |
| `TYPECHANGE` together with `TRANSFORMED` | The types are compared, and both flags keep them until the switch | A missing flag; its effect would appear in the types |
| `FLINCH` in a paused turn when the Pokémon has no pending move | It ends with the turn and nobody can make it move | An error if a new mechanic makes it move again; with Instruct or Dancer it is compared |
| `SAVEDQUASH` | It is the order of a pending action, which Showdown keeps in its queue | A wrong order of a move delayed by Quash after a pause; its result still appears |
| Counters of an absent effect, of a status or of a field condition | Nobody reads them | Nothing |
| Syrup Bomb without turns left is absent | The engine removes it one step earlier | A wrong turn for its removal |
| The flags `legal` of the bridge are not used | The options already contain that check | Nothing |
| Teams of 4 or 5 are completed with empty Pokémon | The engine needs six | Nothing: they have no HP |

A difference that could change a later result is not normalized. For example, the
turns of confusion are compared although the engine counts them in another way.
The form that a transformed Pokémon will restore is compared too, with its moves.
The converter keeps a partial trap, its remaining turns and its source's roster
identity while Showdown keeps the volatile. In Champions, the
`partiallytrapped` residual handler in Showdown's `data/conditions.ts` removes
the trap if its source has left the field, has fainted or has just entered.

### Signatures

A signature groups the divergences with one cause. It has the kind and the cause
and, for an outcome, the field: `outcome: Life Orb: hp`,
`probability: accuracy of Will-O-Wisp`, `options: extra move blocked by Taunt`.
Species, numbers, sides, exit codes and line numbers are left out, except the
species of a Mega Evolution and the name that the engine does not define, which
are the cause.

The cause comes only from general rules on the difference and on the Showdown log:
the effect that the log names, the modifier that explains the ratio of the
damage, the move that fails, or the reason why a Pokémon does not act. For a
probability it is the random event that separates the classes. There is no list of
known bugs.

These rules have a cost:

- A leaf reports at most three causes, and only the first one when there are
  more. A field explained by another difference, such as damage after a wrong
  boost, is not a cause. All the fields are in `detail`.
- Each view reports one probability signature, the one with the largest
  deviation.
- The nearest branch can be another outcome of the turn when the right one does
  not exist or differs in more fields. The signature then names a consequence. The
  probability of a class that mixes several leaves is divided between them in
  proportion, so its cause can also be a consequence of the outcome divergence.
- An extra engine branch is not reported when the decision already has its cause.
- When nothing in the log explains a difference, the signature is
  `no visible cause` and can join different bugs. Check its detail.
- Two bugs of the same effect on the same field share a signature.

## Alternatives considered

- **Sample Showdown many times.** Simple, but it needs thousands of repetitions
  to see a chance of 1 %, and it gives statistical errors in every probability.
- **Force the engine to follow the path of Showdown.** It checks one outcome of
  each turn and says nothing about the probabilities.
- **Explore the 16 rolls.** Exact, but the number of leaves is multiplied by 16
  in each hit, and the engine does not have those branches to compare with.
- **An HP tolerance.** It would hide errors of rounding and modifiers, which are
  common and real.
- **Signatures closer to the difference, with every field that changes.** They
  gave more than twice as many signatures in the same 600 battles, most of them
  the same bugs in another combination of fields or with another move.
- **A list of known bugs to name the signatures.** It would hide a new bug behind
  an old name.

## Consequences

- A clean report means that the engine agrees with Showdown on the decisions of
  those battles, within the limits of the tables above. It does not prove that
  other decisions agree.
- A larger leaf budget reduces the unexplored mass and can find rare outcomes, so
  it can change the divergences. Compare only runs with the same budget.
- The comparator covers `gen9championsvgc2026regmd` and rejects other formats
  that are not doubles of the Champions mod, and teams of fewer than four
  Pokémon. Each member of a team needs a different name.
- Another format needs a review of `convert.ts`, of the ignored fields in
  `state-text.ts` and of the random calls in `normalize.ts`. Unknown random calls
  are reported as comparator errors.
- A new collapse needs a case in `collapse.test.ts`. A new normalization needs
  proof in the engine code that no later result can change, a test and a row in
  its table.
- A change in the signature rules changes the baseline, which must be updated in
  the same change.
