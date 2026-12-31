# Run Showdown as a native executable compiled with Bun

## Status

Accepted

## Date

2026-12-30

## Context

The parity comparator (issue #632) runs Pokémon Showdown millions of times, so
the way it is executed sets how many battles a run can cover. The issue asks to
measure Node, Bun, `bun build --compile` (bundled, with JIT) and `bun compile`
(native code ahead of time, experimental) before choosing.

Conditions:

- Pokémon Showdown `7aa073fb2e466ad984fa24619312f87e42543a46`, Node 26.15.1,
  Bun 1.5.0, Windows 11 x64, Ryzen 9 5900X, no other load.
- 300 complete `gen9championsvgc2026regmd` battles (4,503 turns) with teams,
  seeds and choices fixed in advance. Every variant replays the same file.
- One process per run. Each run plays for 30 seconds to warm up and is then
  measured for 180 seconds. The order of the variants rotates between runs.
- The hash of the battle logs is identical in every run of every variant.
- Startup is the median of 12 processes that load Showdown and play one battle.

| Variant | Source | Runs | Battles/s | Turns/s | Against Node | Peak memory | Startup | File size |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Node | `dist/` | 3 | 39.35 | 591 | — | 287 MB | 328 ms | — |
| Bun | `dist/` | 3 | 47.57 | 714 | +21 % | 412 MB | 330 ms | — |
| Bun | TypeScript | 2 | 52.75 | 792 | +34 % | 395 MB | 337 ms | — |
| `bun build --compile` | TypeScript | 2 | 52.08 | 782 | +32 % | 465 MB | 461 ms | 201 MB |
| `bun compile` | TypeScript | 3 | 51.87 | 779 | +32 % | 227 MB | 114 ms | 294 MB |

The measurement was stopped once the result was clear. Bun on TypeScript and
`bun build --compile` have two runs instead of three, and the variants were not
compared with several processes.

The finished comparator, built with `bun compile`, runs the fixed suite of 219
battles in 17.7 s with 8 processes, 12.6 s with 12, 10.4 s with 16 and about
9 s with 24 on the same machine.

`bun compile` embeds the data that Showdown finds with `readdirSync` and
computed `require` paths. `bun build --compile` does not: it needs a generated
index of static imports to work without the checkout.

## Decision

Deliver the comparator as an executable built with `bun compile` from the
TypeScript sources of the pinned Showdown commit, with a pinned Bun version.

The issue set another rule: compile only if a compiled variant is at least 15 %
faster than the best uncompiled one. That rule rejects the compiler, because
`bun compile` is 2 % slower than Bun on TypeScript. The maintainer replaced it
before the final figures were known: compile if the result is similar to or
better than Node, which the previous audit used, because `bun compile` is new
and is expected to improve. Similar was defined as at least 95 % of the battles
per second of Node, with identical results.

## Alternatives considered

- **Bun on TypeScript.** Equally fast and without a build step. It uses 74 %
  more memory and needs the Showdown checkout at run time. It remains supported
  and is the first fallback if a Bun release breaks the executable.
- **`bun build --compile`.** Same speed, but more memory, slower startup and an
  index to generate.
- **Node.** The slowest variant. It remains supported as the reference that the
  executable is checked against.

## Consequences

- The same sources run in Node, in Bun and as an executable, and a check proves
  that the three give the same report.
- `bun compile` is experimental and only builds for the platform it runs on.
  Changing the Bun version requires that check and a new measurement.
- Executables are build artifacts of each Showdown commit and are never
  committed.
