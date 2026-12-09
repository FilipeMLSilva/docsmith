# Contributing to Docsmith

Thanks for taking a look. Docsmith is a small agent skill plus a model-free CLI, and a good bug report is as
welcome as a patch.

## Ways to help

- **Report a bug.** Something it documented wrongly, a file it should have left out, a crash. The command you ran and
  the JSON it printed are usually enough.
- **Improve the docs.** If something in the README or `docs/TECHNICAL.md` confused you, it will confuse others.
- **Teach it a language.** Test-file conventions, generated-file endings and ignored folders live in
  `cli/src/engine/languages.json`, plain data you can edit without writing Rust.
- **Add tests.** More fixtures under `cli/tests/fixtures/repo` and more cases in `cli/tests/cli.rs` are always useful.

## Getting set up

```
git clone https://github.com/FilipeMLSilva/docsmith
cd docsmith
cargo test
```

Rust (stable) is all you need. The CLI is in `cli/` (the engine is in `cli/src/engine/`); the skill your agent loads
is the `docsmith/` folder, with `SKILL.md` and the references it reads. To try your build on a repository:
`cargo run -- status <repo> --human`.

## How a pull request flows

1. Fork the repository and create a branch.
2. Make your change. If it changes behaviour, add or update a test in `cli/tests/cli.rs`.
3. Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
4. Open a pull request and fill in the short template.
5. CI runs on Windows, Linux and macOS and has to be green.
6. A maintainer reviews it (see `.github/CODEOWNERS`), may ask for changes, and merges it.

One thing to keep in mind: the CLI never calls a model and never touches the network. That is the point of it, so
changes that would add either are not a fit.

## Good first contributions

- More structure rules: inheritance and implementation relations for another language, or another construct in
  one of the five it reads (TypeScript, Python, Kotlin, Rust, Go), each with a fixture and a test.
- A fixture for a language only partly covered, so its test and generated-file rules are checked end to end.
- A case for `search` with headings that repeat across documents, to check the citations stay unique.
- Clearer error messages: find one that left you guessing and reword it.

## Security

Please do not open a public issue for a vulnerability. Use GitHub's private vulnerability reporting: open the
repository's **Security** tab and choose **Report a vulnerability**.

## Licence

By contributing you agree that your work is released under the project's MIT licence (see `LICENSE`).
