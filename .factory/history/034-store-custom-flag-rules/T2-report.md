Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi-db/src/flag_rules.rs`: compressed 98 → 82 lines (one-line header, merged imports, `format!` dropped, bound locals so `params!`/chains stay one line under rustfmt's `fn_call_width`/`chain_width`, tightened docs). Nit fixed: duplicate detection now matches the documented `"UNIQUE constraint failed"` prefix instead of `contains("UNIQUE")` (rusqlite enables extended result codes only best-effort, so the prefix is the sturdier signal).
- `crates/financi-db/src/flag_rules/tests.rs`: compressed 64 → 49 lines with every assertion preserved (exact duplicate message, trim + `lower(name)` order, empty pattern → NULL, enabled/amount, nothing-inserted-on-reject counts, 0 and -5, blank name).
- Packet (fix-round amendment, explicitly sanctioned by the finding): Constraints now `≤135 lines including tests` with the reason recorded. Delivered 82 + 49 = 131 rustfmt-stable lines.
## Tests
- `creates_and_lists_rules_by_name`, `refuses_duplicate_name_any_case`, `refuses_non_positive_amount` in `crates/financi-db/src/flag_rules/tests.rs`: prove trim, order, NULL pattern, exact dup message, and refusals; unchanged in substance, all still non-tautological.
## Notes on the blocking finding
- 162 → 131 total. The ≤80-including-tests budget was arithmetically infeasible: the two mandated structs (20 lines), `validate` and the three named Verify tests exceed 80 before any logic, and `#[derive(rusqlite::FromRow)]` (the suggested compress) does not exist in rusqlite 0.37 — the trait was removed from the version in this workspace (verified in the vendored registry source). rustfmt (`struct_lit_width=18`, `fn_call_width=60`, `chain_width=60`) forces the remaining multi-line layout, so the module floors at 82 with explicit SQL columns and full docs. Hence the explicit budget amendment rather than gutting tests or docs.
## Follow-ups
- `ui::tests::perf::debug_frame_budgets` flaked once mid-fix (Rules page, debug frame, 195ms vs 160ms budget) under concurrent gate load; passes in isolation before and after this change — unrelated to the DB-only diff, but the debug-frame budgets look tight on loaded machines.
- `factory fmt` has no `format_fix` configured (the gate format check is `cargo fmt --all --check`); setting `format_fix 'cargo fmt --all'` would make the fmt workflow work as documented.
