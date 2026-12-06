Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-core/src/lib.rs`: `StatementParser` gains required `fn display_name(&self) -> &'static str` (documented as the 3.61 preview/picker name, same as the `institutions` seed).
- `crates/financi-parsers/src/amex.rs`: `display_name` returns "American Express".
- `crates/financi-parsers/src/simplii.rs`: `display_name` returns "Simplii Financial".
- `crates/financi/src/flow.rs`: deleted `institution_label` (the match); the demo test now calls `parser(id).unwrap().display_name()`.
- `crates/financi/src/ui/imports.rs`: preview tag uses `p.display_name()` instead of `flow::institution_label(p.as_ref())`.
- `crates/financi-parsers/tests/registry.rs`: new `display_names_come_from_parsers`; `Preamble` mock implements `display_name`.
~45 changed lines; no `row_hash` inputs touched (AC3: Amex/Simplii fixtures and hashes pass unchanged).
## Tests
- `display_names_come_from_parsers` in `crates/financi-parsers/tests/registry.rs`: proves the exact 3.61 strings come from the parsers themselves and every registered parser supplies a non-empty name (written first, failed with "no method named display_name", then passed).
- `loads_and_detects_each_demo_export` in `crates/financi/src/flow.rs`: labels resolve through the registry lookups the import flow uses.
- Existing import preview label tests (incl. the `imports:institution:American Express` paint assertions in `ui/tests/imports/account.rs`) pass unchanged via the full gate.
## Follow-ups
- Env repair, not code: the first gate attempt failed with SQLite "disk I/O error" / "Disk quota exceeded" — /tmp (6.6GB tmpfs, usrquota) held 115k leaked `financi-ui-db-*` test dirs (~2GB) from finished slot runs. I deleted only ones idle >2h with `find -delete` (down to ~4.9k dirs, tmpfs 2.0GB -> 305MB) and the gate then passed. The leak itself (UI tests not removing their temp DB dirs) is a test-hygiene issue outside this packet.
- `factory fmt` doesn't exist in this factory build (`factory: unknown command`); the one rustfmt nit was fixed by hand to match rustfmt's suggested line.
