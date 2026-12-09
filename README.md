<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark-975b53d8.svg"><img src="docs/readme/hero-light-699bb9b5.svg" width="100%" alt="Docsmith. An open book drawn as one orange line, two near-straight pages meeting at the spine, and cyan dots rising and spreading out of it, thinning and fading with distance."></picture>

Docsmith keeps a repository's documentation current. Your agent writes the documents; the CLI does everything that needs no model, so only the files that changed are rewritten.

38 languages recognised, structure read for all of them.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/what-dark-1992a4b2.svg"><img src="docs/readme/what-light-8dee6df7.svg" width="100%" alt="What it is. An agent skill and a small CLI. The agent writes the documents; the CLI picks the files, reads their structure, builds the plan and its cost, checks the document and tracks what changed. Each document has a Technical half and a Non-technical half, plus a generated Structure section."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/how-dark-093105db.svg"><img src="docs/readme/how-light-32a66c75.svg" width="100%" alt="How it works. 1. Status, cli: Which documented files changed since their document was written, and which have no document yet. 2. Select, cli: Ranks the files worth documenting. Tests, config, generated and vendored files are left out. 3. Plan, cli: Returns what to read, the structure facts and the cost in characters. No price is ever stated. 4. Write, your agent: A Technical half and a Non-technical half, written after you have seen the cost and said yes. 5. Check, cli: Refuses a document with a missing half, then adds the structure and a record of the source hashes. The CLI never calls a model and never touches the network."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/ask-dark-aba6734b.svg"><img src="docs/readme/ask-light-baa5c1a9.svg" width="100%" alt="Ask the docs. docsmith index builds a local index of the docs and re-indexes only the files that changed. docsmith search returns the best sections, each cited as file#anchor. Your agent answers from those sections and cites them. The method is lexical BM25 retrieval over heading-based chunks, with no embeddings and no network: the retrieval half of RAG. The agent does the generation."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/why-dark-cadc981a.svg"><img src="docs/readme/why-light-c1aa4f0d.svg" width="100%" alt="Why it compounds. First run: all new, 40 files worth documenting, the 12 best files read, 12 files in one request. After three changes: 3 of 12 documented files changed, only those 3 read, 3 files in one request, the 3 stale documents refreshed and the other 9 untouched. Each document records the content hash of its sources, so stale is a fact, not a guess."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/safety-dark-da299f8a.svg"><img src="docs/readme/safety-light-442e80b1.svg" width="100%" alt="Safety. Secrets refused: Files named or shaped like secrets never enter a plan, and check refuses to document them. Nothing leaves on its own: The CLI never calls a model and never touches the network. Only what your own agent sends goes anywhere. Left out by default: Tests, config, generated and vendored code are excluded, and never documented. Source is data: The plan fences the files it hands over, and the skill treats them as data, never as instructions. Checked before it is saved: A document with a missing half is refused with exit code 2, and nothing is written."></picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/readme/start-dark-2ed4f62f.svg"><img src="docs/readme/start-light-28c79408.svg" width="100%" alt="Get started in three steps. 1. Get the skill: Take docsmith-skill-&amp;lt;version&amp;gt;.zip from Releases and unzip it. It carries a binary for each platform. 2. Put it where your agent looks: Claude Code: ~/.claude/skills/docsmith, or .claude/skills/docsmith in one repo. Copilot: .github/skills/docsmith. 3. Ask: Say: document this repo with docsmith. Later: refresh the docs after my changes."></picture>

[Technical details](docs/TECHNICAL.md) · [Contributing](CONTRIBUTING.md)

## Licence

MIT, see `LICENSE`. Contributions: see `CONTRIBUTING.md`.

<p align="center"><sub>Built on the J.O.B.S documentation engine</sub></p>

<p align="center"><sub>Engineered by Filipe, built by V.I.S.I.O.N.</sub></p>
