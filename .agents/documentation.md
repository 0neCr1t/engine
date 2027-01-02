# Maintaining documentation

## Structure

- The root [AGENTS.md](../AGENTS.md) is the only index. It holds reading
  conditions and links, never rules. Do not add another index or a README
  inside `.agents/`.
- Every document under `.agents/`, every skill and every document in `docs/` are
  linked from the index. Add, move or delete a document and its index row in the
  same change.
- Each file in `.agents/` covers one topic with instructions an agent can act
  on.
- State a rule once and link to it everywhere else.
- [README.md](../README.md) is for people and does not repeat these rules.
- `rust-ownership` and `rust-unsafe-checker`, under [skills/](skills/), are
  imported and carry their own license files. Change them only to fix a reference
  that does not apply to this repository. The `AGENTS.md` inside
  `rust-unsafe-checker` is part of that skill, not a second index.
- [parity-run](skills/parity-run/SKILL.md) belongs to this repository. Claude Code
  finds it through `.claude/skills/parity-run/SKILL.md`, which only links to it.

## Accuracy

- Verify every claim and command against the source, the manifests and the
  workflows before writing it.
- Do not copy values that have a maintained source, such as dependency versions
  or counts of tests. Link the file that holds them.
- When a change alters structure, commands, contracts, state text or CI, update
  the documents that mention them in the same change.
- Refer to functions and tests by name, not by line number.
- The Python reference takes signatures from the build and every description from
  `reference.rst`. Add each new public class or function there by hand.

## Where rationale goes

| What | Where |
| --- | --- |
| Status, tests, sources and approximations of a doubles mechanic; doubles action and state text | [docs/doubles.md](../docs/doubles.md) |
| Singles state text | [docs/state-format.md](../docs/state-format.md) |
| Decisions, known limitations and pending work of the engines, damage, search and evaluation | [docs/engine-notes.md](../docs/engine-notes.md) |
| Pokémon Showdown code that a function or test follows | [docs/showdown-sources.md](../docs/showdown-sources.md) |
| Public Python API | [reference.rst](../poke-engine-py/docs/source/reference.rst) |
| A frozen contract | [doubles-contracts.md](doubles-contracts.md), only for its [allowed changes](doubles-contracts.md#allowed-changes) or with the user's agreement |
| A decision with real alternatives that none of the above covers | An ADR |

ADRs live in `.agents/decisions/`, named with a four-digit number and a short
kebab-case title. The first ADR creates the folder and a `Decisions` section in
the index. An ADR contains, in this order: a title, `Status`, `Date`, `Context`,
`Decision`, `Alternatives considered` and `Consequences`. To change an accepted
decision, write a new ADR and mark the old one as superseded.

## Before finishing

- Check that every relative link and anchor resolves.
- Read the diff for rules that were lost or that contradict another document.
