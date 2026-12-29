# General rules

poke-engine is a Rust battle simulator and search library with a CLI and PyO3
bindings. This repository is a fork of `pmariglia/poke-engine` that adds
doubles and has diverged from it.

## Scope of a change

- Work from the active branch.
- Follow [the doubles mechanics matrix](../docs/doubles.md) for implementation
  scope and sources.
- Keep changes local. Do not refactor, rename or reformat code the task does
  not need, and avoid reformatting files owned by another worker.
- Add no dependencies.
- The contracts in [singles-compatibility.md](singles-compatibility.md) and
  [doubles-contracts.md](doubles-contracts.md) are frozen. A task that needs to
  change one stops and asks the user first.
- Report problems you find outside the task instead of fixing them on the way.

## Language

- Write code, identifiers, documentation, ADRs, commits, branches and pull
  requests in English.

## Public repository

- This repository is public. Never add secrets, tokens, personal data or paths
  of a local machine.
- Do not name or link private repositories or unpublished documents. The local
  golden corpus named in [build-and-validation.md](build-and-validation.md) is
  the only exception.

## Git

- The base branch is `main`. Work in a new branch and bring changes to `main`
  through a pull request with squash merge.
- Commit messages follow Conventional Commits. Use `feat:` and `fix:` commit
  subjects for behavior; [cliff.toml](../cliff.toml) lists the types the
  changelog groups.
- Never push directly to `main`, force-push or rewrite published history.
- Commit, push, tag or release only when the user asks for it in the current
  task.

## Delivering work

- Run the gates in [build-and-validation.md](build-and-validation.md) that the
  change affects and report real failures instead of working around them.
- State what was verified, what was not and why.
