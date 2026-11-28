# financi

Personal finance desktop app: imports bank CSV exports (Amex, Simplii) into
SQLite and shows spending in a GPUI window. Single user, offline. macOS and
Linux.

**Paths:** every path in these docs is relative to the root of the worktree
you're working in, not the main checkout.

**Read first:** `plan.md` (requirements and settled decisions; grep the
section you need). UI work also reads `docs/ui-conventions.md` and
`docs/gpui.md` (GPUI architecture, practices, pitfalls); backend work
(parsers, `financi-core`, `financi-db`, migrations, `flow.rs` helpers)
skips them.

## Work tracking: factory

Project management lives in [`factory`](../factory), not in markdown. Its
state is in `.factory/factory.db` (git-ignored via `.git/info/exclude`).

- **New feature requests and bug reports** become factory items. Use the
  `factory-feature` skill: it writes a spec with testable `**ACn**`
  criteria, sized tasks with packets, and queues the item with
  `factory ready <id>`. Bugs get kind `fix` and a regression-test AC1.
- **See the queue:** `factory board`; one item: `factory show <id>`;
  the full plan: `factory cat plan <id>`.
- **Build:** `factory run` (overseer, builder and verifier agents; squash
  commits onto the `factory` branch, tagged `vX.Y.Z` per item).
  **Land:** `factory land` fast-forwards `main`; then
  `git push --follow-tags` if the user asks.
- **Code map and lessons** that agents read instead of exploring:
  `factory cat map`, `factory cat lessons`. Refresh after merges with the
  skill's retro mode.
- Gate (what "green" means): `factory gate config` — fmt check, clippy
  `-D warnings`, the full test suite; `scripts/test-focused.sh <file>`
  runs one file's tests. Each factory slot builds into its own
  `.factory/cache/target-<slot>`.

## Commands

Toolchain is pinned in `mise.toml` (`mise install`; tasks: `mise run
build|test|lint|fmt|run|icons|install-desktop|bundle`). Run `git config
core.hooksPath .githooks` once per clone so commits made on `main` by hand
get their semver tag.

```sh
cargo build --workspace
cargo test --workspace --features financi-db/dev-seed      # all tests
cargo clippy --workspace --all-targets --features financi-db/dev-seed
cargo fmt --all
cargo run -p financi                                          # the app
mise run icons          # re-render assets/icon/png from the SVG (rsvg-convert)
mise run install-desktop  # Linux: install the .desktop file + hicolor icons
mise run bundle         # macOS: build target/release/financi.app with the .icns
```

Dev switches (debug builds only):

- `FINANCI_DB=/tmp/dev.sqlite` — use a scratch DB, never the real one in the
  OS app data dir.
- `FINANCI_DEV_SEED=1` — fill an empty DB with synthetic data;
  `FINANCI_DEV_SEED=large` — the scale fixture (1 000 rules, 80 categories,
  100 000 rows over 10 years).
- `FINANCI_DEV_OPEN=fixtures/demo/amex-sep-nov.csv` — open a file's import
  preview at startup.

Opt-in check against real exports on this machine (prints counts only):
`FINANCI_SAMPLE_AMEX=… FINANCI_SAMPLE_SIMPLII_CHEQUING=… cargo test -p
financi-parsers --test real_samples -- --ignored --nocapture`

## Rules

- **Tests and synthetic data with every change.** Unit tests for logic,
  fixture files for parsers, UI tests in the style of
  `crates/financi/src/ui/tests/`. Never commit real bank data (CSV files
  are git-ignored except under `**/fixtures/**`).
- Conventional Commits: `feat(scope): …`, `fix: …`, `test: …`, `docs: …`,
  `refactor: …`, `chore: …`. Keep every commit building with tests
  passing. Never push unless the user asks.
- **Keep files small.** Split a file when working on it costs too much
  context (rough signal: ~2,000 lines). Tests go in a sibling module file
  (`src/x.rs` declares `#[cfg(test)] mod tests;`, tests in
  `src/x/tests.rs`), big test files split by feature
  (`ui/tests/dashboard/*.rs`). Splits are pure moves in their own
  `refactor:` commit, keeping public paths with `pub use`.
- Migrations: `0001_init.sql` is frozen. Add new numbered files.
- Money is integer cents; negative = money out. Row hashes use raw exported
  strings; don't normalize before hashing.
- All DB access from the UI goes through `DbWorker`.
- Layout, spacing, colors and formats for every view are in
  `docs/ui-conventions.md`; follow it for any UI change. When a change
  contradicts it, update the convention in the same commit instead of
  adding an exception.
- **Changes made by hand** (outside `factory run`): work on a branch or
  worktree, and run the gate (`factory gate`) before committing.
