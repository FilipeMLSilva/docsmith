# Contributing

Docsmith is small and development is paused. Changes are accepted only by pull request, and every pull
request needs a review from a code owner (see `.github/CODEOWNERS`) before it is merged. No direct pushes.

Before opening one: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must
pass, and a change to behaviour needs a test in `cli/tests/cli.rs`. Keep the CLI model-free and
network-free: that is the point of it.
