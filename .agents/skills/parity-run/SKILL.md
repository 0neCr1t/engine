---
name: parity-run
description: Write a prompt for the orquestador skill that hunts for unknown bugs, playing hundreds of thousands of battles against Pokémon Showdown while small models review the differences, and opens the new verified ones as issues. Use only with /parity-run or when the user asks for that massive search. Not for checking a fix, a branch or a pull request with the comparator, which .agents/parity.md covers.
---

# Massive parity run

This is a search for differences that nobody knows yet, over hundreds of
thousands of random battles of `main`. It takes hours and fixes nothing.

Do not use it while fixing an issue or reviewing a change. To reproduce a case,
run the fixed suite or compare 1,000 battles before and after a change, follow
[.agents/parity.md](../../parity.md) and run the comparator directly.

Deliver one prompt, ready to paste in another session, that starts with
`/orquestador`. Do not run the comparator, launch agents, open issues or write
files. The `orquestador` skill and its `orq` CLI are user tools, not part of this
repository. If `orq` is missing, say so and stop.

## 1. Choose the reviewers

1. Run `orq validar` and read `proveedores.json` in the data folder of `orq`:
   `ORQ_DATA_DIR`, or `%LOCALAPPDATA%\OrquestadorDesktop` on Windows.
2. List the providers with `habilitado: true`. For each one take its smallest
   enabled model, which is enough for this review: `gama` `ligero`, and
   `estandar` if it has none. Offer a `premium` model only when the provider has
   nothing smaller, and say so. Leave out the models that `orq modelo listar`
   shows as `baneado`.
3. Ask the user which of those providers to use, with several answers allowed.
   Show the exact model of each one. Say that choosing it also authorizes its
   first use on that computer, because night mode rejects untested models.

This is the only question. Take anything else from the request, or use these
defaults:

| Value | Default |
| --- | --- |
| Battles | 700,000 |
| Deadline | None |
| Issue labels | `parity-run`, `bug` and the ones that describe the bug |
| Assignee | The `gh` account that opens the issue |

## 2. Write the prompt

- Fill in the template, in the language of the user. Remove the lines that do
  not apply.
- The prompt must work on any computer. Do not write hardware, local paths,
  measured speeds or quota figures in it: the orchestrator finds them out.
- If the user gives a deadline, add it to the decisions, size the last batch to
  end before it and leave time to close.
- If the user says who will fix the issues, add that label or assignee.
- Read [parity/README.md](../../../parity/README.md) and correct the template if
  a command has changed.

Give the prompt in a single code block. After it, tell the user that the run uses
all the processor for hours, and that the battles finished depend on the speed
that the orchestrator measures at the start.

## Template

````markdown
/orquestador Play <battles> battles with the parity comparator of `engine` against Pokémon Showdown, review the differences with <models> and open the new verified issues

Modo: noche

## Context
- Project: local clone of `0neCr1t/engine`, branch `main`. Find it by its remote, starting with the current folder. If there is none, clone it in a new folder.
- Project rules, mandatory for you and for every worker: `AGENTS.md`, `.agents/general.md`, `.agents/parity.md`, `.agents/no-comments-policy.md`, `parity/README.md` and `.agents/decisions/0002-parity-comparison-method.md` (method, tolerances and limits).
- The comparator plays each battle in Showdown, which is always the reference, and compares the legal options, the results and their probabilities with the engine at every decision.
- Decisions of the user:
  1. Target: <battles> battles. <Deadline, if any.>
  2. Reviewers: <provider/model list>, during the whole run. Their first use on this computer is authorized.
  3. You supervise: they propose, and you verify each finding with a real comparison before opening anything.
  4. Nothing is fixed in this run.
- Expect many more signatures than bugs: one cause appears with many moves, and open issues already explain most of them. A finding is probably a duplicate.
- Recommended strategy: one comparator process that you launch in batches, and read-only workers that review the finished batches at the same time. One separate worktree keeps the commit fixed. No worker writes product code.

## Models and quota
- Use only the reviewers above, at their highest effort. If `orq seleccionar` proposes another one, use `--forzar <provider>/<model> --motivo "decision of the user"`.
- Before registering the run, check with `orq modelo listar` that they are authorized or used. If one is missing, run `orq modelo autorizar` with the reason "authorized by the user in this request". If one is banned or disabled, leave it so, continue with the others and report it.
- Follow the quota reserves of `orq`. When a short window runs out, wait for its reset and continue. When the weekly quota of every reviewer runs out, do not wait for days: finish the battles and leave the pending review in order.

## Skill always (mandatory)
Load and apply the `always` skill before starting: `~/.claude/skills/always/SKILL.md` in Claude and `~/.agents/skills/always/SKILL.md` in other agents. Resolve `~` and check that the file exists. Every brief must order the worker to read and apply the absolute path for its provider and include the rule of not writing comments in code.

## Mandatory guarantees
- `always` and the project rules in every brief.
- Verifiable acceptance criteria.
- No issue is opened unless you have reproduced the bug.
- `checklist` and an independent review of the diff do not apply, because the product does not change. If there is a diff, undo only your own changes and report it.
- Evaluations recorded in the history.
- Tree of subagents in the final summary.
- The approvals of the `orquestador` skill.

## Limits
- Always use `gh ... --repo 0neCr1t/engine`. It is a fork: never open, comment on or link anything in the original repository, and do not mention its author.
- This request authorizes creating issues and the `parity-run` label, and commenting on an open issue when a case changes its scope. It does not authorize commits, branches, pushes, pull requests, merges, closing issues or changes to `parity/baseline.json`.
- Only you write on GitHub. Never publish local paths, personal data, email addresses or secrets.
- Other sessions may use the same clone. Do not touch their worktrees, branches, caches or processes, do not switch the branch of the clone and do not use `git stash`.

## Steps
First save this request, word for word, in `<scratch>/encargo.md`.

1. **Prepare.**
   - Check the free processor, memory and disk, and the requirements of `parity/README.md`. Reserve the disk that its "Large runs" section gives for this number of battles, plus the battles files. If another build or comparator is running, wait for it; do not kill it.
   - Fetch, and create a detached worktree at `origin/main`. That commit stays fixed for the whole run. Write it down.
   - In the worktree, build the bridge with `CARGO_TARGET_DIR` in the scratchpad, and the executable with `node parity/src/build.ts`, which uses less memory than Node. Do not reuse an older one. Without Bun, use Node.
   - Reuse a prepared Showdown through `SHOWDOWN_ROOT` only if it is at the commit of `parity/SHOWDOWN_COMMIT`. Otherwise run `node parity/src/setup.ts`.
   - Save every open and closed issue in a local JSON file with its number, title, body, state and labels. Workers search there. Refresh it every hour and after opening issues.
   - Create the `parity-run` label if it does not exist.
2. **Calibrate.** Play about 1,000 battles with each of three values of `--jobs`, for example 65 %, 80 % and 90 % of the threads. Keep the fastest one that leaves room for your checks and for the memory. Write down the expected duration. Do not lower `--leaf-budget`: it hides differences.
3. **Play in batches, without stopping.**
   - A script chains batches of 20 to 30 minutes until the target, each one with its own `--seed` and `--id-prefix`:
     - `generate --out <batch>.json --count <n> --seed <s> --id-prefix <p> --isolate parity/suites/isolated.json`
     - `run --battles <batch>.json --baseline parity/baseline.json --out <dir> --jobs <j> --bridge <bridge>`
   - Exit code 1 is normal: there are new differences. Exit code 2 is an error: read the message before going on. `--resume` continues a batch that was cut.
   - `report` only merges shards of one file. Merge the `report.json` files of the batches with a script in the scratchpad that adds the cases of each signature and keeps a reproducible example.
4. **Prepare the review.** After each batch update a queue in the scratchpad, with a state for each signature: pending, in review, duplicate of #n, candidate, opened #n, or discarded with a reason.
   - Group the signatures by probable cause: the same move, ability, item or field. The name of a signature is a hint, not a proof.
   - Order them by number of cases. Keep a part of each round for rare ones, and give priority to `engine-panic`, `engine-crash`, `engine-timeout`, `reversal` and `options`.
   - Do not repeat signatures that are already decided. Of the known ones, review only those with `issue: null` in the baseline.
   - Run `reproduce` yourself and save the detail of each case in a file, so that a read-only worker does not need to run anything.
5. **Review with the chosen models.** Keep one or two workers for each provider while there is a queue, each one with a different group of 20 to 40 signatures. The brief asks them to:
   - Read the detail and identify the mechanic that really fails.
   - Cite the file and line in Showdown, looking first in the mod of the format, and the engine code responsible.
   - Search the JSON of issues, open and closed, by mechanic, move, ability, item and function, and say which terms they searched and which issues they ruled out and why.
   - Answer for each cause: signatures and cases, expected and actual result, citations, the issue that covers it or "no issue", and confidence. "I do not know" is a valid answer; an invented citation is not.
6. **Verify each candidate yourself.**
   - Reproduce it at the fixed commit. If `origin/main` has moved, do it also with a bridge built from it, and discard the candidate if it no longer happens.
   - Read the code of Showdown and of the engine and confirm the cause.
   - Write a minimal battle with forced `decisions` that isolates the mechanic, and a control without it that matches. A few battles are enough.
   - Search for duplicates on GitHub again. If an open issue covers the cause, do not open another. If it is closed and the bug is still in `main`, open a new one that cites it.
   - If the engine matches the code of Showdown, the error is in the comparator or is a tolerance of ADR 0002. Do not open an engine issue: put it in the summary.
7. **Open the issue** as soon as it is verified, one for each cause and not for each signature, in the language and format of the existing issues. Include the symptom, the expected result, the minimal battle in the body, the cause, the source in Showdown, a proposal, acceptance criteria, the affected gates, the signatures, their cases, the battles played and the commit of the engine. Labels: `parity-run`, `bug` and the ones that describe it. Assignee: `@me`.
8. **Close** when the battles end and the queue is decided, or when there is no quota left to review.
   - Keep the `report.json` files, the queue, the reports and what is needed to reproduce the unverified candidates in a folder next to the clone, outside the repository.
   - Then end your processes, and delete your worktree, build caches and battles files. Close the run in `orq`.

## If the comparator fails
Stop the batches if two equal runs give different results, if comparator errors are no longer isolated, or if the code of Showdown repeatedly contradicts the report. Do not fix it or work around it. Write down the command, the case, the output and the expected result, and open no issue that depends on that result.

## Acceptance criteria
- The target number of battles was played, or the summary justifies the stop, with the exact number of battles and compared decisions.
- Each issue has your own reproduction in the current `main`, a citation of Showdown, a control and a search for duplicates.
- Each signature is decided or listed as pending with its number of cases.
- The product has no changes and none of your processes is running.

## Conditional steps
- `security-audit`: does not apply, because no code changes.
- End to end: the run itself uses the real engine and Showdown.
- Visual review: does not apply, because there is no interface.

## Final summary
Brief: start and end times, battles and speed, percentage of decisions compared, signatures seen, issues opened with their severity, most frequent duplicates with their issue, discarded candidates and why, pending review in order of cases, comparator errors, decisions taken without asking, quota with its time, folder of the data and tree of subagents.
````
