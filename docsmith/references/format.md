# Document format

A document you write for `docsmith check` has exactly two parts, in this order, and nothing before the first
heading that you want kept:

```
## Technical

For engineers: how the business logic and the user interface are structured, the key flows, the data and
rules, and where each lives (cite file paths). Say what was seen only in outline.

## Non-technical

For a product owner or tester, in plain language with no code identifiers: what the product does, what a
user sees and can do, and the business rules in everyday words.
```

Rules the check enforces:

- Both headings are present (`## Technical`, `## Non-technical`; a level-1 or level-3 heading with the same
  words also counts) and both halves have text. Otherwise it exits with code 2 and writes nothing.
- Every source file named with `--file` exists, is worth documenting (not a test, config, generated or
  vendored file) and holds no secret-shaped content.

What `check --write` adds, so you never write it yourself:

- A header naming the source files used, and a "Partial source" note when a file was only partly shown.
- A `## Structure (read from the code)` section: every type, what it extends, implements or mixes in, and the
  top-level functions, read from the code without a model.
- A final comment `<!-- docsmith-sources: {...} -->` recording each source file's content hash. `docsmith
  status` compares those hashes with the files on disk, which is how only changed files get refreshed.
  Leave that comment in place.

Checking an already written document again (a refresh) is fine: the generated parts are replaced, not
duplicated, and the source files are read from its header when you pass no `--file`.
