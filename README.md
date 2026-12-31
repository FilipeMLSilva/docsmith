<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-hero-night.png"><img src="docs/readme/docsmith-hero-day.png" width="100%" alt="Docsmith, documentation that knows what changed. A made-up project has two current documents and one to refresh, because its source changed."></picture>

Docsmith keeps your documentation current. The agent you already use, such as Claude Code or GitHub Copilot, writes the documents. Docsmith tells it which ones, and checks the result.

[**Download**](https://github.com/FilipeMLSilva/docsmith/releases/latest) · [Get started](#get-started) · [Technical details](docs/TECHNICAL.md)

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-run-night.gif"><img src="docs/readme/docsmith-run-day.gif" width="100%" alt="Docsmith in a real VS Code window, on a made-up project. The code changes a limit from five to eight. Docsmith reports one document out of date, the agent rewrites it, and everything is current again."></picture>

<p align="center"><sub>The real window with a made-up project.</sub></p>

## How it works

<picture><source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/readme/docsmith-how-phone-night.png"><source media="(max-width: 600px)" srcset="docs/readme/docsmith-how-phone-day.png"><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-how-night.png"><img src="docs/readme/docsmith-how-day.png" width="100%" alt="Four steps. Compare: finds the files that changed since their document was written. Gather: picks what to read, and says how much it is, and you say go. Write: your agent rewrites those documents. Check: refuses an incomplete draft, and saves a good one."></picture>

- **Only what changed.** If three files changed, only their documents are rewritten.
- **Ask the docs.** A search answers from the documents and links to the section.
- **Private.** Docsmith never calls a model, never touches the network, and refuses files that look like secrets.

## One document, two readers

<picture><source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/readme/docsmith-inside-phone-night.png"><source media="(max-width: 600px)" srcset="docs/readme/docsmith-inside-phone-day.png"><source media="(prefers-color-scheme: dark)" srcset="docs/readme/docsmith-inside-night.png"><img src="docs/readme/docsmith-inside-day.png" width="100%" alt="Inside one document. A technical half for engineers and a non-technical half for a product owner or tester, both written by the agent. The structure, read from the code, and the version of the source, both added by Docsmith."></picture>

Docsmith reads the structure from the code itself, in 38 languages.

## Get started

1. Download `docsmith-skill-<version>.zip` from [Releases](https://github.com/FilipeMLSilva/docsmith/releases/latest) and unzip it.
2. Put the `docsmith` folder in `~/.claude/skills/` for Claude Code, or `.github/skills/` for GitHub Copilot.
3. Ask your agent: *document this repo with docsmith*. Later: *refresh the docs after my changes*.

## Under the hood

Written in Rust, as one small program for Windows, macOS and Linux. The full story is in the [technical details](docs/TECHNICAL.md).

[Contributing](CONTRIBUTING.md) · MIT licence, see [LICENSE](LICENSE)

<p align="center"><sub>Built on the J.O.B.S documentation engine. Engineered by Filipe, built by V.I.S.I.O.N.</sub></p>
