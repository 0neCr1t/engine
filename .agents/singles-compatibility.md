# Singles compatibility

Singles must stay identical bit for bit, including instructions and order, probability bits, serialized state, and CLI output. Every doubles-only type, field, variant, and branch lives behind `cfg(feature = "doubles")`. The singles golden corpus must produce an empty diff, including for legacy singles inputs in doubles-enabled binaries. Any build with `doubles` and gen1, gen2, or gen3 must fail at `compile_error!`.

[Contract v3.7](doubles-contracts.md#doubles-contracts-v3--frozen), timed
volatiles, records a deliberate singles change. The golden corpus commands are in
[build-and-validation.md](build-and-validation.md#golden-corpus-git-bash-from-powershell).
