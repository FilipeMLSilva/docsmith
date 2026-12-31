<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-hero-night.png"><img src="docs/readme/docsmith-hero-day.png" width="100%" alt="Docsmith, documentation that knows what changed. A made-up project has two current documents and one to refresh, because its source changed."></picture>

Docsmith keeps a repository's documentation current. The agent you already use, such as Claude Code or GitHub Copilot, writes the documents. A small command-line tool does the rest: it picks the files, checks the result and remembers what each document was written from.

[**Download**](https://github.com/FilipeMLSilva/docsmith/releases/latest) · [Get started](#get-started) · [Technical details](docs/TECHNICAL.md)

## It knows what is out of date

Every document records the exact version of its source files. Change one file, and only its document needs work:

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-run-night.gif"><img src="docs/readme/docsmith-run-day.gif" width="100%" alt="Docsmith on a made-up project. The code changes a limit from five to eight. Docsmith reports one document out of date, the agent rewrites it, Docsmith checks and saves it, and a search answers with the new text."></picture>

<p align="center"><sub>Real output on a made-up project.</sub></p>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-halves-night.png"><img src="docs/readme/docsmith-halves-day.png" width="100%" alt="One document, two readers. The Technical half is for engineers, the Non-technical half for a product owner or tester. The example is about searching a widget list."></picture>

Each document also lists the types and functions it covers. That part is read straight from the code, without a model. 38 languages are recognised.

## Ask the docs

Your agent can search the documents and answer with the section it used. The search is local, without a model. If nothing matches, it says so.

## The loop

| Step | Who | What happens |
|---|---|---|
| Status | Docsmith | Finds the documents whose source changed |
| Select | Docsmith | Ranks the files worth documenting |
| Plan | Docsmith | Gathers what to read and shows its size |
| Write | **Your agent** | Writes both halves, after you say yes |
| Check | Docsmith | Refuses a document with a missing half, then records its sources |

## Safe by default

- The tool never calls a model and never touches the network. Only what your own agent sends goes anywhere.
- Files that look like secrets are refused. Tests, config and generated code are left out.
- You see the cost, in characters, before your agent writes anything.

## Get started

1. Download `docsmith-skill-<version>.zip` from [Releases](https://github.com/FilipeMLSilva/docsmith/releases/latest) and unzip it.
2. Put the `docsmith` folder where your agent looks:
   - Claude Code: `~/.claude/skills/docsmith`
   - GitHub Copilot: `.github/skills/docsmith`
3. Ask your agent: *document this repo with docsmith*. Later: *refresh the docs after my changes*.

[Technical details](docs/TECHNICAL.md) · [Contributing](CONTRIBUTING.md) · MIT licence, see [LICENSE](LICENSE)

<p align="center"><sub>Built on the J.O.B.S documentation engine</sub></p>

<p align="center"><sub>Engineered by Filipe, built by V.I.S.I.O.N.</sub></p>
