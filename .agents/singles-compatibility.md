# Singles compatibility

Singles must stay identical bit for bit, including instructions and order, probability bits, serialized state, and CLI output, except for the [deliberate changes](#deliberate-changes) below. Every doubles-only type, field, variant, and branch lives behind `cfg(feature = "doubles")`. The singles golden corpus must produce an empty diff, including for legacy singles inputs in doubles-enabled binaries. Any build with `doubles` and gen1, gen2, or gen3 must fail at `compile_error!`.

## Deliberate changes

- A mechanic that differs from Pokémon Showdown is corrected to match it. The
  same pull request regenerates only the part of the golden corpus that the
  correction changes and explains why each difference is expected.
- State text and action text grow only as
  [the doubles contracts](doubles-contracts.md#allowed-changes) allow.
- [Contracts v3.7 to v3.10](doubles-contracts.md#doubles-contracts-v3--frozen),
  timed volatiles, the Obstruct volatile, the Supreme Overlord count and the
  newly switched volatile, are four of these changes.

Any other difference in the corpus is a regression. How to run and update it is
in [tests/golden/README.md](../tests/golden/README.md).
