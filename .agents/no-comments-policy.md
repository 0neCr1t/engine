# Mandatory rule: no comments in code

Never write a comment in an authored file of this repository:

- Rust: `//`, `/* */`, `///` and `//!`, in `src/`, `tests/`, `data/` and
  `poke-engine-py/src/`.
- Python: `#` and docstrings, in modules, stubs (`.pyi`), tests, examples and
  the Sphinx configuration.
- JavaScript: `//` and `/* */`.
- TOML, YAML, the Makefile, shell scripts, batch files, requirements files and
  `.gitignore`: `#`, `REM` and `::`.

This covers source, tests, configuration, workflows and scripts. Attributes
such as `#[test]` are not comments. Neither are the `<!-- 0 -->` marks in
[cliff.toml](../cliff.toml): they are inside strings and order the changelog
groups.

## Instead of a comment

- If code needs a comment to be understood, change the code in the simplest
  way: rename, extract or reduce its complexity.
- If a decision, limitation, data format or source is not evident from the
  code, write it where
  [documentation.md](documentation.md#where-rationale-goes) places it.
- Document the public Python API in
  [reference.rst](../poke-engine-py/docs/source/reference.rst), not in
  docstrings or in the `///` that PyO3 turns into docstrings.
- Turn an example that must keep working into a test, not into a doctest.
- Separate arrange, act and assert in tests with blank lines, not labels.
- When you change code that carries a comment, remove the comment.

## Exceptions

- `// SAFETY:` immediately before an `unsafe` block, and a `# Safety` section in
  the documentation comment of a public `unsafe` function. They state the
  invariant that makes the code sound, or what the caller must guarantee, and
  nothing else. [code-style.md](code-style.md#unsafe-code) has the rules.
- Shebang lines.
- Generated files that are not edited by hand and their headers, such as
  `Cargo.lock`.
- The code examples inside the imported skills under [skills/](skills/).

## Why

Agents read a comment instead of the code, trust it and stop reviewing the code
critically, so a bug that contradicts the comment goes unnoticed. `unsafe` is
the exception because the compiler cannot check it: the reviewer needs the
claimed invariant next to the block in order to dispute it.
