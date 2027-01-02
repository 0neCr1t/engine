# Agent documentation index

Read the documents below before the corresponding work. Follow links
explicitly; this index does not load their contents. Paths are relative to this
repository.

## Topics

| When | Read |
| --- | --- |
| Every task | [.agents/general.md](.agents/general.md) |
| Writing or editing code, tests, configuration, workflows or scripts | [.agents/no-comments-policy.md](.agents/no-comments-policy.md) |
| Finding or changing the module responsible for something | [.agents/architecture.md](.agents/architecture.md) |
| Changing code that singles use, a codec or the CLI output | [.agents/singles-compatibility.md](.agents/singles-compatibility.md) |
| Changing doubles, shared turn or damage code, state text, action text or the Python API | [.agents/doubles-contracts.md](.agents/doubles-contracts.md) |
| Writing or editing Rust or Python, or handling `unsafe` | [.agents/code-style.md](.agents/code-style.md) |
| Changing behavior or tests | [.agents/testing.md](.agents/testing.md) |
| Building, validating a change, or changing the Makefile or CI | [.agents/build-and-validation.md](.agents/build-and-validation.md) |
| Fixing or changing anything that can reach a doubles mechanic of Champions, investigating a difference with Pokémon Showdown, or a failed `parity` check | [.agents/parity.md](.agents/parity.md) |
| Checking that singles do not change, or updating their expected output | [tests/golden/README.md](tests/golden/README.md) |
| Changing the parity comparator, its suites or its Showdown commit, or looking up its commands | [parity/README.md](parity/README.md) |
| Changing documentation, agent instructions or ADRs | [.agents/documentation.md](.agents/documentation.md) |

## Technical references

| When | Read |
| --- | --- |
| Changing a doubles mechanic, or checking its status, tests and sources | [docs/doubles.md](docs/doubles.md) |
| Reading, writing or parsing singles state text | [docs/state-format.md](docs/state-format.md) |
| Changing a generation engine, damage, search or evaluation, or checking a known limitation | [docs/engine-notes.md](docs/engine-notes.md) |
| Checking which Pokémon Showdown code a function or test follows | [docs/showdown-sources.md](docs/showdown-sources.md) |
| Changing the public Python API | [poke-engine-py/docs/source/reference.rst](poke-engine-py/docs/source/reference.rst) |

## Decisions

| When | Read |
| --- | --- |
| Changing how the parity comparator runs Showdown, or its Bun version | [0001 Run Showdown as a native executable compiled with Bun](.agents/decisions/0001-compiled-showdown-runtime.md) |
| Changing how the parity comparator decides that two results differ, or its tolerances | [0002 Parity comparison method](.agents/decisions/0002-parity-comparison-method.md) |

## Skills

| When | Read |
| --- | --- |
| Designing ownership, borrowing or lifetimes, or fixing a borrow-checker error | [.agents/skills/rust-ownership/SKILL.md](.agents/skills/rust-ownership/SKILL.md) |
| Proposing, writing or reviewing `unsafe` code or a foreign function interface | [.agents/skills/rust-unsafe-checker/SKILL.md](.agents/skills/rust-unsafe-checker/SKILL.md) |
| Preparing a massive search for unknown differences with Showdown, when the user asks for it; never to check a change | [.agents/skills/parity-run/SKILL.md](.agents/skills/parity-run/SKILL.md) |

## For people

| Topic | Read |
| --- | --- |
| What the engine is, how to build it and how to use the CLI | [README.md](README.md) |
| Python package | [poke-engine-py/readme.md](poke-engine-py/readme.md) |
| Released changes | [CHANGELOG.md](CHANGELOG.md) |
