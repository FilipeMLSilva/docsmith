# Docsmith

Docsmith is an agent skill plus a small CLI that keeps a repository's documentation current. The agent you
already use (Claude Code, GitHub Copilot, any agent that reads the open Agent Skills format) writes the
documents. The `docsmith` CLI does everything that needs no model: it picks the files worth documenting,
reads their structure (types, inheritance, functions, across language families, without a parser), builds the
plan and its cost in characters, checks the document, and tells the agent which files changed since the
document was written. The CLI never calls a model and never touches the network.

Each document has two halves: **Technical** for engineers and **Non-technical** for a product owner or
tester, plus a generated Structure section the agent cannot get wrong.

Status: development is paused.

## Why it is worth more the longer you use it

Numbers below are an illustration. One run on a fresh repo looks like any other generated documentation. The value is what happens next.

| | First run | After three changes |
|---|---|---|
| `docsmith status` | all new: 40 files worth documenting, none documented | 3 of 12 documented files changed; refresh exactly those |
| What the agent reads | the 12 best files | only the 3 changed files |
| Cost shown before writing | 12 files, one request | 3 files, one request |
| Documents | written | the 3 stale ones refreshed, the other 9 untouched |

Documents carry a record of the content hash of each source file, so "what is stale" is a fact, not a guess.

## Install

Copy the `docsmith/` folder (the one holding `SKILL.md`) into a skills folder:

- Claude Code, for you: `~/.claude/skills/docsmith`
- Claude Code, for one repo: `.claude/skills/docsmith`
- GitHub Copilot: `.github/skills/docsmith` in the repo (agent skills); or add a line to
  `.github/copilot-instructions.md` telling the agent to follow `docsmith/SKILL.md`.

Then ask the agent: "document this repo with docsmith", "refresh the docs after my changes", or "what do the
docs say about refunds?".

The skill bundles a Windows x64 binary. Linux and macOS binaries are not built yet; build one with Rust
installed: `cargo install --path cli`, and the launcher in `docsmith/scripts/` will use it from your PATH.

## The CLI

```
docsmith select <repo> [--max N]
docsmith structure <file>
docsmith plan <repo|files...> [--repo DIR] [--max N] [--context-chars N] [--changed]
docsmith check <doc.md> [--repo DIR] [--file PATH]... [--write OUT]
docsmith status <repo>
docsmith index <docs-dir>
docsmith search <query...> [--docs DIR] [--limit N]
```

JSON by default, `--human` for text. `check` exits 2 when a half is missing or a refused file is named.
Build and test: `cargo test` at the repository root.

## Credit

Docsmith is built on the J.O.B.S documentation engine.

## Licence

MIT, see `LICENSE`. Contributions: see `CONTRIBUTING.md`.
