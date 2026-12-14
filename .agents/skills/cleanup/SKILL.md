---
name: "cleanup"
description: "Clean up a codebase without changing its behavior: remove dead code and unused imports, variables and dependencies, and refactor overly long or duplicated functions."
---

# Cleanup: make a codebase clean

Goal: simpler, more readable code **with identical behavior**. Every change must be verifiable and revertible independently of the others.

## Hard rules

- **No behavior changes.** A refactor that alters an output, a public signature or a side effect is not cleanup: flag it, don't apply it.
- **Never delete based on a tool's output alone.** Dead-code detectors produce false positives. Verify every deletion by hand (see "Pitfalls").
- **Public API: ask first.** Anything exported by a published library, exposed via HTTP/CLI, or consumed by another repo stays in place unless the user confirms.
- **Do not touch**: generated code, `vendor/`, `node_modules/`, database migrations that have already been applied, lockfiles (except through the package manager), files listed in `.gitignore`.
- **Follow existing conventions** (style, naming, structure). Clean up; don't rewrite the project to your own taste.
- **Never mix a global reformat with logic changes.** Formatting goes in a separate commit, or isn't done at all.

## Step 1: Scope

1. Determine the scope: the whole repo, one directory, or only changed files (`git diff --name-only main...`). If unclear, ask.
2. Detect the language(s), package manager, and the test, lint, typecheck and build commands (README, `package.json`, `Makefile`, `pyproject.toml`, CI in `.github/workflows/`, etc.).
3. Check that `git status` is clean. If not, stop and ask. Create a branch `cleanup/<date-or-topic>`.
4. **Establish a baseline**: run tests, lint, typecheck and build *before* any change and record what already fails. Pre-existing failures must not be blamed on the cleanup.
5. If an area you plan to refactor has no tests, say so. Offer to write characterization tests before touching its logic, or limit yourself to safe deletions in that area.

## Step 2: Audit (read-only)

Use the tools available for the language. Install them as dev tools if needed, but don't add them permanently to the project without agreement.

| Language | Dead code / unused exports | Imports, variables | Unused dependencies |
|---|---|---|---|
| JS / TS | `npx knip` | `eslint` (`no-unused-vars`), `tsc --noUnusedLocals --noUnusedParameters` | `knip`, `npx depcheck` |
| Python | `vulture` | `ruff check --select F401,F841,ERA` | `deptry` |
| Go | `staticcheck` (U1000), `deadcode` | `go vet` | `go mod tidy` (compare the diff before keeping it) |
| Rust | `dead_code` warnings from `cargo check`, `cargo clippy` | `cargo clippy` | `cargo machete` |
| Java / Kotlin | PMD (`UnusedPrivateMethod`, etc.), compiler warnings | same | `dependency:analyze` (Maven) |
| PHP | `phpstan`, `psalm --find-dead-code` | same | `composer-unused` |

Then complete by hand what the tools miss:

- **Dead code**: functions, classes, methods, constants, variables and parameters that are never used; unreachable branches (`if (false)`, code after `return`); feature flags stuck on one value.
- **Commented-out code**: blocks of code left in comments. Git keeps the history, so they can go. Keep `TODO`/`FIXME` comments, but list them.
- **Orphan files**: modules never imported, assets never referenced, obsolete scripts.
- **Duplication**: near-identical blocks in 2+ places (`npx jscpd` works for many languages).
- **Complexity**: overly long functions (rough guide: over 50 lines), deep nesting (over 3 levels), too many parameters (over 4–5), multiple responsibilities.
- **Readability**: misleading or cryptic names, magic numbers, unreadable boolean conditions, leftover debug logs (`console.log`, `print`, `dbg!`).

## Step 3: Verify every deletion candidate

Before deleting a symbol, search the **entire** repo (not just the scope) with `grep -rn` / `rg`, including tests, configs, templates and docs.

### Common pitfalls (false positives)

- Dynamic usage: reflection, `getattr`, `importlib`, `require(variable)`, dependency injection, names built by string concatenation.
- Framework conventions: routes and handlers registered by decorator, lifecycle hooks, CLI commands, scheduled jobs, Django signals, pytest fixtures, components loaded by name, magic methods (`__str__`, `toJSON`, etc.).
- Entry points: `main`, scripts in `package.json`/`pyproject.toml`, Dockerfile, CI, Lambda/cloud handlers.
- References outside code: YAML/JSON config, HTML templates, SQL, docs, other repos.
- Interfaces: a method never called directly but that implements an interface or overrides a parent method.
- Exports of a published library: used by external consumers you can't see here.

### Classification

Put each finding in one category:

- **Safe**: private or local, no references found, no plausible pitfall (unused import, dead local variable, private function never called).
- **Needs review**: no static references, but a plausible pitfall (export, name that could be called dynamically, orphan file).
- **Risky / out of scope**: public API, behavior change, refactor without tests.

## Step 4: Present the plan

Before modifying anything, present a short report:

- baseline (what passes and what already fails);
- findings by category (Safe / Needs review / Risky) with file and line;
- proposed refactors, each with its benefit in one line;
- planned order of application.

Then ask for approval. If the user said to apply directly, apply only **Safe** items and list the rest.

## Step 5: Apply in small batches

Recommended order, **one commit per batch**:

1. Unused imports and variables.
2. Dead code and commented-out code.
3. Orphan files.
4. Unused dependencies (through the package manager, so the lockfile is updated).
5. Refactors, one per commit when possible: extract function, deduplicate, early returns to reduce nesting, renames, named constants.
6. (Optional, only if asked) automatic formatting, in its own commit.

After **each** batch: rerun tests, lint, typecheck and build. If anything breaks compared with the baseline, revert the batch (`git restore` / `git reset --hard HEAD`), understand why, and retry at a finer grain or drop that item.

Commit messages: `cleanup: <what>` (e.g. `cleanup: remove unused helpers in utils/date.ts`).

### Refactoring principles

- Prefer the simplest change that genuinely improves readability. Don't introduce an abstraction (class, pattern, layer) for a single use.
- Deduplicate only when the blocks really are the same thing, not merely similar by coincidence (rule of three: from 3 occurrences, or 2 that are very close).
- Apply a rename everywhere (use the language's refactoring tool or an exhaustive `rg`).
- Don't change the order of side effects or the error handling.

## Step 6: Final report

End with a brief summary:

- what was deleted and refactored (lines removed: `git diff --stat main...`);
- test and build results, compared with the baseline;
- what was left aside and why (Needs review, Risky), for the user to decide;
- the `TODO`/`FIXME` comments found.

Do not push, open a PR or merge without an explicit request.
