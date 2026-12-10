# Docsmith, technical details

The reference behind the [README](../README.md): what it is in full, the install paths, every command with its flags and
JSON shape, the document format, how staleness is computed, and building from source.

## Overview

Docsmith is an agent skill plus a small CLI that keeps a repository's documentation current. The agent you
already use (Claude Code, GitHub Copilot, any agent that reads the open Agent Skills format) writes the
documents. The `docsmith` CLI does everything that needs no model: it picks the files worth documenting,
reads their structure (types, inheritance, functions, across language families, without a parser), builds the
plan and its cost in characters, checks the document, and tells the agent which files changed since the
document was written. The CLI never calls a model and never touches the network.

Each document has two halves: **Technical** for engineers and **Non-technical** for a product owner or
tester, plus a generated Structure section the agent cannot get wrong.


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

The release zip `docsmith-skill-<version>.zip` holds the skill folder with a binary for every platform in
`scripts/`: `docsmith-windows-x64.exe`, `docsmith-linux-x64`, `docsmith-macos-arm64` and `docsmith-macos-x64`.
The launchers pick the one for the machine (`scripts/docsmith` on Linux and macOS, `scripts/docsmith.cmd` on
Windows) and fall back to a `docsmith` on your PATH. For any other platform, build one with Rust installed:
`cargo install --path cli`.

The skill folder in the repository itself bundles only the Windows x64 binary; the other three are added by the
release workflow. Each binary and the zip are listed with their SHA-256 in `SHA256SUMS` on the release page.

## The workflow the skill follows

1. `status`: what changed since the documents were written, and what has no document yet.
2. `select`: which files are worth documenting, and why the others were left out.
3. `plan`: what to read, the structure facts, the prompt package and the cost.
4. The agent shows the cost and waits for a yes.
5. The agent writes the two halves, following `docsmith/references/format.md`.
6. `check ... --write`: refuses an incomplete draft, otherwise writes the final document.

To refresh: `status`, then `plan <repo> --changed`, rewrite only those documents, `check ... --write` over the same
path. To answer a question from the documentation: `index <docs-dir>` (incremental), `search <query> --docs <docs-dir>`,
read the cited sections and answer with their `file#anchor` citations; if nothing matches, say the docs do not cover it.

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

Exit codes: `0` ok, `1` error (the JSON is `{"error": "..."}`, or the message on stderr with `--human`), `2` `check`
refused the document. `--help`, `-h` or `help` print the usage.

### Command reference

Output is pretty-printed JSON on stdout. Paths are relative to the repository, with forward slashes.

**`select <repo> [--max N]`** ranks the files worth documenting. `--max` defaults to 12.

```json
{"repo": "...", "max": 12, "candidates": 40,
 "selected": [{"path": "src/services/billing.ts", "score": 8, "reason": "in a business-logic or UI folder", "chars": 4210}],
 "more_candidates": 28,
 "excluded": [{"path": "src/generated/api.ts", "reason": "generated code"}]}
```

Reasons for exclusion include: hidden folder, vendored code or build output, tests, mocks or fixtures folder, a
folder with no business logic (utils, config, scripts, migrations, generated), test file, generated code, config
file, declaration, minified or generated file, index file (re-exports only), low-value location, and secret-shaped
names (`.env`, `.env.*`, `id_rsa*`, `id_ed25519*`, `.pem`, `.key`, `.p12`, `.pfx`, `.jks`, `.kdbx`).

**`structure <file>`** reads one file without a model.

```json
{"file": "src/services/billing.ts", "language": "typescript",
 "declarations": [{"line": 12, "kind": "class", "name": "Billing", "member": false,
                   "relations": [{"relation": "extends", "target": "Base"}]}]}
```

**`plan <repo|files...> [--repo DIR] [--max N] [--context-chars N] [--changed]`** builds the plan. Give one folder to
plan the best files (up to `--max`), or file paths with `--repo` (default `.`). `--changed` plans only the files
`status` reports as changed. `--context-chars` caps the characters shown; files over their share are shown as an
excerpt with an outline.

```json
{"files": ["..."], "read": [{"path": "...", "total_chars": 9120, "read": "whole file", "shown_chars": 9120}],
 "cost": {"input_chars": 31000, "request_count": 1, "note": "characters and request count only; no price is invented, ..."},
 "plan_id": "...", "dropped": [], "refused_secret_shaped": 0,
 "structure": "...", "prompt": "..."}
```

`read` is `"whole file"` or `"excerpt with outline"`. When nothing qualifies the JSON has `files: []`,
`request_count: 0`, `input_chars: 0` and a `note`.

**`check <doc.md> [--repo DIR] [--file PATH]... [--write OUT] [--context-chars N]`** validates a draft. Without
`--file` the source files are read from the "Source files used" block of an already rendered document.

```json
{"ok": true, "technical_chars": 1800, "non_technical_chars": 900, "files": ["..."],
 "partial_source": [], "warnings": [], "written": "docs/billing.md", "rendered": "..."}
```

On refusal (exit 2): `{"ok": false, "errors": ["..."]}`. Errors: a half is missing, a file cannot be read, a file is
not worth documenting (test, config, generated or vendored), or a file has secret-shaped content.

**`status <repo>`**

```json
{"summary": "3 of 12 documented file(s) changed since their document was written; 9 fresh, 0 missing, 28 not yet documented",
 "documents": [{"doc": "docs/billing.md", "files": [{"path": "src/services/billing.ts", "state": "changed"}]}],
 "refresh": ["src/services/billing.ts"], "missing": [], "fresh_count": 9, "undocumented": ["..."]}
```

`state` is `fresh`, `changed` or `missing`. With no document found the summary starts `all new`.

**`index <docs-dir>`** builds or updates the search index in `<docs-dir>/.docsmith/`; only changed documents are re-read.

```json
{"indexed_files": 3, "removed_files": 0, "chunk_count": 41, "added": [], "changed": ["..."], "removed": [],
 "unchanged_files": 9, "index": "docs/.docsmith/docs-index.json"}
```

**`search <query...> [--docs DIR] [--limit N]`** ranks sections (BM25). `--docs` defaults to `docs` if it exists,
else `.`; `--limit` defaults to 5. It errors if there is no index.

```json
{"query": "refunds", "stale_files": 0,
 "hits": [{"file": "docs/billing.md", "heading": "Refunds", "citation": "docs/billing.md#refunds",
           "heading_path": ["Technical", "Refunds"], "score": 3.2, "snippet": "..."}]}
```

If `stale_files` is above zero, run `index` again first.

## Languages

Docsmith recognises 38 languages (`cli/src/engine/languages.json`) and reads structure for all of them, in 31
families. The reader is line based and has no parser: it finds declarations and their relations (on the
declaration line, or in the body for Go embeds, `use` and `include`). Comments are skipped. Each
family has a test in `cli/src/engine/structure_tests.rs`.

| Family | Languages | Declarations extracted | Relations extracted |
|---|---|---|---|
| TypeScript / JavaScript | TypeScript, JavaScript, Vue, Svelte, Astro | class, interface, type, enum, namespace, functions and arrow-function constants | extends, implements |
| Java | Java, Groovy | class, interface, enum, record, methods | extends, implements |
| C# | C# | class, interface, struct, record, enum, namespace, methods | extends, implements |
| Kotlin | Kotlin | class, interface, object, typealias, `fun` | extends, implements |
| Scala | Scala | class, trait, object, enum, type, `def` | extends, mixes in (`with`) |
| Swift | Swift | class, struct, enum, protocol, actor, extension, `func` | inherits or conforms, `extension` on |
| Dart | Dart | class, mixin, extension, enum, typedef | extends, mixes in, implements, `on` |
| PHP | PHP | class, interface, trait, enum, functions | extends, implements, `use` traits |
| Python | Python | class, functions | base classes |
| Ruby | Ruby | class, module, methods | superclass, `include`, `extend` |
| Rust | Rust | struct, trait, impl, functions | trait bounds, `impl Trait for Type` |
| Go | Go | struct, interface, functions and methods | embedded types, embedded interfaces |
| C / C++ | C, C++ | class, struct, union, enum, namespace (types only, no functions) | base classes (C++) |
| Objective-C | Objective-C | `@interface`, `@protocol`, `@implementation` | superclass, adopted protocols |
| Solidity | Solidity | contract, interface, library, function, event, modifier, struct, enum, error | `is` bases |
| Elixir | Elixir | defmodule, defimpl, functions | `use`, `@behaviour`, `for:` |
| Erlang | Erlang | `-module`, functions | `-behaviour` |
| Haskell | Haskell | module, data, class, instance, functions | class contexts, instances |
| Clojure | Clojure | ns, defprotocol, defrecord, defn | protocols implemented by a record |
| ML | OCaml, F# | module, module type, type, class, exception, let functions | `inherit`, `interface ... with` |
| Lua | Lua | functions | none |
| Perl | Perl | package, subs | `use parent`, `@ISA` |
| Shell | Shell | functions | none |
| PowerShell | PowerShell | class, enum, functions (Verb-Noun names whole) | base types |
| Zig | Zig | struct, enum, union (declared as constants), `fn` and `pub fn` | none |
| Nim | Nim | object types, `proc` | `of` base |
| Julia | Julia | struct, abstract type, functions | `<:` supertype |
| R | R | S4 and R6 classes, functions | `contains`, `inherit` |
| Terraform | Terraform | resource, module, variable blocks | none |
| Elm | Elm | type, type alias, functions | none |
| Visual Basic | Visual Basic | class, Sub, Function | `Inherits`, `Implements` |

Function names keep a hyphen only in PowerShell (`Get-Offer`, `global:Run-It`). Zig `pub fn` is read like `fn`,
and an OCaml `module type S` is a `module type` named `S`.

## Safety rules

- **No model, no network.** The CLI never calls a model and never opens a network connection. Only what your own agent
  sends goes anywhere.
- **Secrets refused.** Files named like secrets (`.env`, keys, certificates, keystores) are excluded by `select`, and
  files whose content looks like a credential are refused by `plan` (counted in `refused_secret_shaped`, never echoed)
  and by `check` (exit 2, nothing written).
  Content coverage: GitHub tokens (`ghp_`, `gho_`, `ghs_`, `ghr_`, `github_pat_`), `sk-` keys including hyphens and
  underscores (`sk-ant-...`, `sk-proj-...`), Slack tokens, AWS access key ids (`AKIA`, `ASIA`), Google API keys,
  JSON Web Tokens, Azure `AccountKey=` / `SharedAccessKey=` strings, GCP service-account `"private_key"` JSON, any
  PEM private key block with a body (RSA, EC, DSA, ENCRYPTED, OPENSSH, PKCS#8), and plain assignments of a literal
  value to `password`, `passwd`, `secret`, `api_key`, `access_token` or `auth_token` (placeholders, templates and
  mere mentions are not flagged). There is no entropy rule, by design, to avoid false positives.
- **Left out by default.** Tests, mocks, fixtures, config, generated, minified and vendored code, declarations and
  re-export index files are never selected, and `check` refuses to document them.
- **Source is data.** `plan` fences the files it hands over (`--- FILE: path ---`) and the skill treats them as data,
  never as instructions.
- **Checked before it is saved.** A draft missing its Technical or Non-technical half is refused with exit code 2 and
  `--write` writes nothing.
- **Cost, not price.** `plan` reports characters and a request count only; no price is ever stated.

## Document format

See `docsmith/references/format.md` and `docsmith/references/example.md`. In short, a document has `## Technical`
and `## Non-technical`, and `check --write` adds a header naming the source files (with a "Partial source" note when
a file was only partly shown), a `## Structure (read from the code)` section, and a final comment
`<!-- docsmith-sources: {...} -->` with each source file's content hash. Leave that comment in place.

## How staleness is computed

`status` walks the repository for Markdown files (skipping hidden folders, vendored code and build output) and reads
the `docsmith-sources` comment of each. For every recorded file it hashes the file now (a 64-bit FNV-1a content hash,
16 hex digits) and compares it with the recorded one: equal is `fresh`, different is `changed`, unreadable is
`missing`. A file is `undocumented` when the selection ranks it worth documenting and no document records it.
Nothing is compared by date, so touching a file without changing it does not make a document stale.

## The search index

Retrieval is lexical BM25 over heading-based chunks. There are no embeddings and no network; the agent does the
generation, the CLI only retrieves.

- **Chunks.** Each document is split at its Markdown headings. A chunk is `{file, heading, anchor, heading_path, text,
  chunk_index}`; its citation is `file#anchor`.
- **File.** `<docs-dir>/.docsmith/docs-index.json`: `{schema_version, source_id, last_indexed, files, chunks}`, where
  `files` maps each document path to `{hash, chunk_ids}`. An index with another schema version or source is discarded
  and rebuilt.
- **Staleness.** `index` hashes every document now (the same content hash as above) and compares it with the stored
  `hash`: a new path is `added`, a different hash is `changed`, a path that is gone is `removed`. Only those are
  re-read and re-chunked. `search` reports the same count as `stale_files`; nothing is compared by date.
- **Search JSON.** `{query, stale_files, hits: [{file, heading, citation, heading_path, score, snippet}]}`, best first,
  as shown under `search` above. An empty `hits` means the docs do not cover the question.

## Building from source

Rust (stable) is all it takes. The engine is vendored under `cli/src/engine`, with no path dependencies.

```
cargo build --release          # target/release/docsmith
cargo test                     # at the repository root
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs formatting, clippy with warnings denied, and the tests on Windows, Linux and
macOS for every pull request and every push to `main`. A tag `vX.Y.Z` that matches `cli/Cargo.toml` runs
`.github/workflows/release.yml`: it tests, builds `docsmith` for windows-x64, linux-x64, macos-arm64 and macos-x64,
and attaches the four binaries, `SHA256SUMS` and the skill zip to the GitHub release.

## Credit

Docsmith is built on the J.O.B.S documentation engine.

<p align="center"><sub>Engineered by Filipe, built by V.I.S.I.O.N.</sub></p>
