Verdict: PASS

## AC check
- AC2: ✅ `new_flag_rule_flags_history` opens the form via `flags:new-rule`, types name/amount, clicks `flags:new-rule-add`, and asserts the `flags:group:rule:Big purchase` group paints (proves `rescan_flag_rule` ran over the seeded -60 000 history row), the form closes, and the toast reads exactly "Flagged 1 transactions"; the reload path it waits on (`flags.len() == 1`) exercises `Changed(Domains::FLAGS)`. `duplicate_flag_name_shows_error` asserts the error paints under the form (`flags:new-rule-error`), the form stays open, the amount input keeps "500", and the DB still holds one rule. Form fields match the AC: Name, Amount over, shared `SubChoices` picker with "Any category…" placeholder, Merchant contains, Cancel + primary Add flag. Non-positive/unparsable amount is handled by the existing tested `financi_core::parse::cents` plus a `> 0` filter with the exact packet error string. `factory test crates/financi/src/ui/tests/flags.rs` PASS; `factory gate --item 37 --task 2` PASS.

## Findings
- [nit] `crates/financi/src/ui/flags.rs:426`: if `create_flag_rule` succeeds but `rescan_flag_rule` fails, the rule is already persisted while the Err arm keeps the form open without reloading `rules` — a retry then fails as duplicate with no visible rule. Packet prescribed this single-job shape; rare (local SQLite) — consider committing both in one txn or refetching rules on error.
- [nit] `crates/financi/src/ui/flags.rs:409`: the "Enter an amount above 0" branch has no UI test (packet's Verify listed only the two tests, so acceptable; a one-line click-add-with-"abc" test would close it).
- [nit] `crates/financi/src/ui/flags.rs:249`: closing and reopening the section while the form is open leaves the form and drafts showing; AC doesn't specify, but resetting `new_rule_open` in `toggle_thresholds` would be tidier.
- [nit] Packet budget "≤80 changed lines" exceeded (flags.rs +197/-2, much of it GPUI form scaffolding and doc comments); consistent with verified T1 (+171) and no scope creep — flagged only as budget drift.

No debug leftovers; diff scope matches the packet exactly (flags.rs, its tests, conventions paragraph).
