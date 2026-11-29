# Cybri Usage Rules

This file is the prescriptive DO / NEVER contract for working in Cybri. Everything else an agent needs, the Intent tooling, the rule library, the critics, the hooks and the gate, is in `AGENTS.md`, which `intent agents sync` keeps current; this file is seeded once and never overwritten, so it carries only what the project owns.

## Project conventions

- The tree, the boards, and the commit messages are public (hv's decisions 3 and 8). Put no local path, address, key, or fingerprint in them, and no client's name (hv's decision 25).
- Never read, print, search, or copy `config/.env` or `.env` in the checkout's root: they hold hv's secrets. Search the root with `git grep` only.
- Push main only through `bin/devbin push-scanned`, after its `--check` (hv's decision 27).

## NEVER DO

- Never edit `AGENTS.md` directly; `intent agents sync` regenerates it.
- Never edit the hook stanzas in `.claude/settings.json`; re-apply them with `intent claude upgrade --apply`.
- Never bypass the pre-commit hook with `--no-verify` on shared branches without a justification in the commit message. Find the hook git actually runs with `git rev-parse --git-path hooks`: it is `.git/hooks` by default, and elsewhere when `core.hooksPath` is set.
- Never create steel thread or work package directories by hand; use `intent st new` and `intent wp new`.
- Never edit `status:` fields in a thread's frontmatter; use the `intent st` and `intent wp` lifecycle verbs.
- Never wrap lines in markdown files by hand.
