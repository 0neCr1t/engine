# Timed volatiles

Disable, Throat Chop, Heal Block, Magnet Rise, Embargo and partial trapping use per-occupant timers in gen4 and later. The existing duration field accepts an optional ` ;t:` suffix without the leading space, followed by six colon-separated integers in that order. Zero means no tracked duration. Disable packs the move slot in the high nibble and remaining turns in the low nibble. Snapshots without the suffix retain the previous untimed behavior.

Disable prevents the recorded move before PP is spent. Throat Chop prevents sound moves. Psychic Noise uses the Heal Block volatile for two turns, while Heal Block lasts five. Magnet Rise and Embargo last five turns. Timers tick during residual processing. Partial trapping expires before its terminal damage tick. Its duration branches uniformly over five or six turns in modern formats and three through six in gen4. Gen4 Disable branches over four through seven turns, with an additional turn when the target has already acted.

Doubles tracks the trapping source by roster identity in an optional seventh timed-volatile value. The trap ends when that source switches or faints. Ally Switch moves the timer and source with the affected occupant. Legacy untimed snapshots do not identify a source.

The pinned Champions learnset has Disable on 32 species, Throat Chop on 73, Magnet Rise on 8 and Psychic Noise on 29. Standalone Heal Block and Embargo have no entries. Fire Spin, Whirlpool and Sand Tomb have 32, 34 and 23 entries respectively. The engine does not model Grip Claw or Binding Band.
