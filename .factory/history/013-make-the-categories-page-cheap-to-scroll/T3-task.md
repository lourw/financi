## Read first (only these; use the line ranges)
- `crates/financi/src/ui/categories/render.rs:888-940`: the rule-list row closure (`let page = rule_page.read(cx)` at 899, `rule_editor_row`/`rule_row` calls at 915/924, `rule_rows_built` counter at 936)
- `crates/financi/src/ui/rules/rows.rs:26` and `:389`: free builders `rule_row` / `rule_editor_row` (`pub(in crate::ui)`)
- `crates/financi/src/ui/rules/mod.rs:646`: re-export replacing the old `Shell` wrapper methods
## Do
- The virtualized Categories rule list builds rows WITHOUT a per-row `Shell` (or Rules-page entity) update: read the Rules page entity once per list build (`let page = rule_page.read(cx)`), pass `editing`/error/preview state into the row closure as plain data, and build rows via the shared free functions `rule_row` / `rule_editor_row` (AC2).
- HEAD NOTE: this change is most likely ALREADY implemented on this worktree (commit 25e5e95; later rounds were empty commits and the gate passed). If the code above already matches, change nothing and record an empty commit. Do not rewrite working code.
## Verify
- `rg -n 'update\(cx' crates/financi/src/ui/categories/render.rs` shows no Shell/page update inside the rule-list row closure.
- Full gate; existing categories + rules tests pass (AC4).
## Constraints
- Do NOT touch `crates/financi/src/ui/tests/perf.rs` or `crates/financi-db/src/seed.rs` — the 500-category seed shape and the perf test belong to the next task (T4).
- ~90 changed lines, or zero if HEAD already matches.
