# Code style

[no-comments-policy.md](no-comments-policy.md) applies to every file.

## Conventions

- Use the engine's generation-gated constants and helpers.
- `cargo fmt` formats Rust and `ruff format` formats `poke-engine-py`. Both are
  checked by the gates in [build-and-validation.md](build-and-validation.md).
- Decide who owns each value before writing the code, following the
  [rust-ownership skill](skills/rust-ownership/SKILL.md).

## Invariants

- Generate each branch from the same canonical input. Applying then reversing a branch must restore the complete state. Balance temporary focus changes on every branch, including misses, faints, and early returns.
- Probability mass per action pair sums to 100 within floating-point tolerance. Preserve legal actions and account for all represented outcomes when coalescing branches.
- New parsers return errors for malformed input and phase-invalid choices. Validate nested fields before indexing or invoking mechanics. Preserve legacy codec behavior for singles.
- Untrusted state text enters through `State::try_deserialize`. Code that builds a doubles `State` directly must call `State::validate()` first: the turn driver does not re-validate on the search hot path.
- Bound joint actions by the per-slot product before pruning: 28 options per slot and 784 per side (40 and 1600 if a format exposed Mega and Tera together). A four-actor move phase has at most 24 actor orders.

## Unsafe code

- Only the two MCTS implementations use `unsafe`. Do not add it anywhere else
  without a decision of the user.
- Before writing or reviewing `unsafe`, read the
  [rust-unsafe-checker skill](skills/rust-unsafe-checker/SKILL.md).
- Write a `// SAFETY:` comment before each `unsafe` block and a `# Safety`
  section on each public `unsafe` function. Check every claim against the code
  before writing it, and update it in the same change that alters the invariant.
- If a block cannot be justified, do not invent a reason: leave it without the
  comment, record it in [engine-notes.md](../docs/engine-notes.md) and report
  it.
- In `src/mcts_threaded.rs`, every node lives in the root `Arc<Node>` or in the
  `Arc<[Node]>` of a `ChildMap` entry until the search ends. Do not remove or
  replace an entry during a search, and never create a `&mut Node`.
- `src/mcts.rs` has a known aliasing problem and four blocks without a
  justification:
  [Known issue: aliasing in `src/mcts.rs`](../docs/engine-notes.md#known-issue-aliasing-in-srcmctsrs).
