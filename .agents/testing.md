# Testing

## Where tests live

- Put integration tests in `tests/*.rs` with a file-level `#![cfg(...)]` as
  needed. A file without the right gate breaks or silently skips a feature
  build.
- Unit tests that need private items live in a `#[cfg(test)]` module next to the
  code.
- `tests/doubles_common/` holds the helpers shared by the doubles tests and
  `tests/fixtures/` the state texts they load.
- Python tests live in `poke-engine-py/python/tests/`. `test_doubles.py` needs a
  doubles build and is skipped without one unless
  `POKE_ENGINE_EXPECT_DOUBLES=1`.
- Tests of the parity comparator live in `parity/test/` and use `node:test`.
  Unit tests of its bridge live in the crate `parity/bridge/`.

## Rules

- Assert exact instructions and round-trip the internal state with apply and
  reverse.
- A behavior change comes with the test that would have failed before it. When
  it is a doubles mechanic, name the test in its row of
  [the mechanics matrix](../docs/doubles.md#mechanics-matrix).
- Each generation is a separate build. Run the tests of every feature the change
  can reach, with and without `doubles`.
- Record the Showdown source of an expected value as
  [documentation.md](documentation.md#where-rationale-goes) describes.

## Parity with Showdown

A change of a doubles mechanic of Champions can make divergences of the fixed
suite appear or disappear. Fix the new ones, or record them in
`parity/baseline.json` in the same change as
[parity/README.md](../parity/README.md) describes. Do not edit the comparator or
the suite to hide a divergence.

## Long doubles runs

`test_doubles_selfplay` plays 10 games in debug and 200 in release.
`POKE_SELFPLAY_GAMES` overrides both.

The strength test compares MCTS with random play. It is ignored by default and
uses a wall-clock budget and an internal RNG, so results vary between runs.
`POKE_STRENGTH_GAMES` and `POKE_STRENGTH_MS` set the number of games and the time
per decision:

```
cargo test --release --no-default-features --features champions,doubles --test test_doubles_strength -- --ignored --nocapture
```

The commands are in [build-and-validation.md](build-and-validation.md).
