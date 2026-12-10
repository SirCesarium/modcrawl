# Contributing to modcrawl

Thanks for considering a contribution. This project relies on people like you.

## Language

Code, comments, documentation, and commit messages are written in English. Issues and pull requests can be in English or Spanish. The maintainer speaks both.

## Before you start

Open an issue before a new feature, a public API change, a JSON contract change, or a new dependency. Small fixes can go straight to a pull request. Keep each PR focused on one change; a maintainer may close what does not fit, with a reason.

## Development

The repository includes a devcontainer, or you can work locally with a current stable Rust toolchain and [Bun](https://bun.sh/) for `web/`.

```sh
./scripts/check.sh
```

It runs formatting, clippy, tests, the WASM check, and the web checks. If Bun is missing, it skips the web half and says so. The WASM check needs `rustup target add wasm32-unknown-unknown`.

Optional Git hooks run a fast format check before each commit and the full suite before each push:

```sh
./scripts/install-hooks.sh
```

## Architecture

| Path | Contents |
| --- | --- |
| `src/core` | Analysis: loader detection, metadata, dependencies, class files, sides. Plain Rust; never writes to the terminal. |
| `src/cmd` | Clap subcommands and shared input handling. One module per command. |
| `src/ui` | Rendering and every write to the terminal. `--json` bypasses it. |
| `src/wasm.rs` | `wasm-bindgen` exports mirroring the CLI commands. |
| `tests/` | Integration tests; `TempJar` lives in `tests/common`. |

Data flows `cmd` → `core` → values, then `ui` renders them. When a result needs a new field, add it to the `core` type: the `--json` path picks it up and `ui` decides how to print it.

Loaders register through the `ModHandler` trait and `REGISTRY`. Each class-file scan exposes `foo` (path), `foo_reader` (any `Read`), and `scan_foo` (returns `ClassScan` with the skipped classes); the `*_complete` variants are crate-internal and parse every candidate instead of trusting the byte-level pre-filter, which is what `--strict` needs.

## Code rules

- Follow the lints in `Cargo.toml`; no `unwrap` or `expect` outside tests. Return errors instead of panicking.
- ‼️ **Library code does not print to stdout.** Rendering belongs in `src/ui`.
- Tests must be deterministic and must not need network access.
- Add doc comments to new public APIs and update user-facing documentation. Docs frontmatter `updated` uses a date and timezone, for example `2026-12-09 UTC-4`.
- Keep the diff focused; do not reformat code you did not change, and do not bump the crate version or `Cargo.lock`.
- Do not add `unsafe` code without a reason and a maintainer's approval.

## Dependencies

Open an issue first and explain what the dependency does, why the standard library is not enough, and its effect on MSRV, binary size, and feature flags. Dependabot handles routine updates.

## CI changes

Only maintainers edit `.github/workflows/`, except Dependabot pull requests. For a new build, operating system, architecture, installer, or check, open an issue with the label that fits: `bug`, `security`, or `enhancement`.

## AI-assisted contributions

AI tools are allowed, and the person who opens the pull request is responsible for the code, tests, and edge cases. Add `[🤖]` to the PR title when AI wrote part of the change. If a fully automated agent opens the PR, the title must use `[🤖 BOT]`. Never put either marker in commit messages. A maintainer adds the `ai-assisted` label. Setup details are in [AI.md](AI.md).

## Commit conventions

Commits follow [Conventional Commits](https://www.conventionalcommits.org/) in English, for example `feat(cli): add --json to the type command`. Common types are `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `chore`, `revert`, and `ci`. Mark a breaking change with `!` and a `BREAKING CHANGE:` footer. Pull request titles are in English.

## Reporting bugs, features, and security issues

Use the issue templates and the label that fits: `bug`, `security`, `enhancement`, `documentation`, or `question`. The full list is on the [labels page](https://github.com/SirCesarium/modcrawl/labels).

## License

By contributing, you agree that your contribution is licensed under the [MIT license](./LICENSE).
