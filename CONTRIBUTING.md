# Contributing

Issues and pull requests are welcome in English or Japanese（日本語でどうぞ）.

## Reporting a file that is read wrongly

- Say which command or function, what it gave and what CLIP STUDIO PAINT
  shows, the CSP version, and the output of `cspf version FILE` and
  `cspf check FILE`.
- **Do not attach artwork**, yours or anyone else's. Make a new small file in
  CSP that shows the same problem.
- For a crash or anything else a hostile file could use, see [SECURITY.md](SECURITY.md).

## Changing the code

- The requirements come first: a change to what the libraries promise goes
  into [docs/requirements.md](docs/requirements.md) in the same pull request
  (in Japanese; a note in English is enough, it will be translated).
- What is learnt about the format goes into [docs/spec/](docs/spec/) with how
  sure it is and what it was checked on.
- Tests use synthetic files only. Files the library writes are opened in CSP
  before a release claims they work.
- Dependencies stay few (SQLite, zlib, PNG) and under licences that go with MIT.
- Do not copy code from projects without a licence, or decrypt CSP's
  encrypted materials.

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all
python -m unittest discover -s python/tests

# Files broken on purpose must give an error, not a crash:
cargo run --profile checked -p csp-lab --example broken_files -- --seconds 20 python/tests/data/*.clip
CSP_FORMAT_CASES=1000 python -m unittest python/tests/test_broken.py
```

Contributions are taken under the [MIT licence](LICENSE).
