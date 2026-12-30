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
file and on the Showdown commit, never on the engine or on the leaf budget. The
engine starts every decision from the state of Showdown converted to state text,
so an error does not accumulate and each decision can be reproduced alone.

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
- **Full view**: with critical hits. It is asked only when a leaf has one. The
  check is inconclusive when a hit faints its target only with some rolls,
  because the engine then divides the branch by roll.

In both views the damage of a hit in Showdown is `trunc(highest roll * 0.925)`,
the value that the engine uses. The hits of Beat Up before the last one use the
mean of the 16 rolls, because the engine does it there. HP has no tolerance.

### Comparison

The two results are state text. `stateFields` splits it into named fields, and
two outcomes are equal when all their fields are equal.

- **Options**: the legal options of each player are compared as sets.
- **Outcomes**: every leaf of Showdown needs an equal engine branch. If there is
  none, the difference with the nearest branch is reported. `nearest` counts each
  field of a Pokémon once, gives more weight to another active Pokémon, to
  another species and to a faint, and decides ties by HP and by probability.
- **Probabilities**: leaves and branches that are equal form a class. The engine
  must give a class at least the probability of Showdown and at most that
  probability plus the unexplored mass, with a tolerance of
  `PROBABILITY_TOLERANCE`. After an outcome divergence the check goes on: the
  fields that differ are ignored and each leaf without a branch is joined to its
  nearest one. A wrong outcome does not hide a wrong probability.

A decision whose branches multiply can keep the engine busy for minutes. A limit
on time would depend on the load of the machine, so the bridge counts the memory
allocations of the engine and stops at 150,000, which is the same for every run.
The largest decision of the fixed suite needs about 81,000. The time limit of 120
seconds remains only for a call that never ends.

An error, panic, crash or timeout of the engine and a state that it does not
restore are divergences. An error of Showdown or of the conversion is a
comparator error.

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
| Critical chance not checked when a normal hit may faint by roll | The engine divides that branch by roll | A wrong critical chance or damage in that decision |
| A fainted Pokémon only compares HP, item, base ability, Mega Evolution and side effects | Its other values are never read | Values left in a fainted Pokémon, if a new mechanic reads them |
| The two states have a winner: volatiles and slots are ignored | The battle is over | Nothing that can be played |
| Only one state has a winner: only who survives is compared | The end of the turn runs on one side only | Another error of the same outcome |
| `lastUsed` only when some move, volatile or lock present reads it; `lastTarget` only with Instruct and after a move | Nobody reads them otherwise | A new move that reads them and is not in `HISTORY_MOVES` |
| `protectStreak` of a Pokémon that entered in a paused turn | The engine writes 0 before anybody reads it | An error if the engine stops writing it |
| `moveLock` during a rampage | `LOCKEDMOVE` already locks the move | A wrong lock flag; its effect still appears in the options |
| `TRAPPED` together with `NORETREAT` | The engine reads `NORETREAT` first | A trap that should remain without No Retreat |
| `SAVEDQUASH` | It is the order of a pending action, which Showdown keeps in its queue | A wrong order of a move delayed by Quash after a pause; its result still appears |
| Counters of an absent effect, of a status or of a field condition | Nobody reads them | Nothing |
| Syrup Bomb without turns left is absent | The engine removes it one step earlier | A wrong turn for its removal |
| The flags `legal` of the bridge are not used | The options already contain that check | Nothing |
| Teams of 4 or 5 are completed with empty Pokémon | The engine needs six | Nothing: they have no HP |

A difference that could change a later result is not normalized. For example, the
trap of Whirlpool whose user has left the field is reported.

### Signatures

A signature groups the divergences with one cause. It has the kind and the cause
and, for an outcome, the field: `outcome: Life Orb: hp`,
`probability: accuracy of Will-O-Wisp`, `options: extra move blocked by Taunt`.
Species, numbers, exit codes and line numbers are left out, except the species
of a Mega Evolution, which is the cause.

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
