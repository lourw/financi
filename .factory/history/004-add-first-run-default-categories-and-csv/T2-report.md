Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/imports.rs`: `LoadStarterRules` joins `actions!(financi, [...])`.
- `crates/financi/src/ui/mod.rs`: `MenuItem::action("Load starter rules…", LoadStarterRules)` in the File menu (below Restore…); `cx.on_action` + `route_to_shell` listener in `ui::init`; `Shell::load_starter_rules` does `go_page(Page::Categories)` then opens the page's form through `self.categories_view` (go_page first so its transient-clearing can't eat the just-opened form).
- `crates/financi/src/ui/categories/mod.rs`: `LOAD_STARTER_RULES` label const; state `starter_preview: Option<StarterPlan>` + `starter_create_missing: bool` (on by default), cleared by `close_transient` and the page-switch reset.
- `crates/financi/src/ui/categories/mutations.rs`: `open_starter_form` (guards `writes_blocked`, no-op while open, `on_db(plan_starter_pack)`) and `confirm_starter_pack` (`on_db_undoable("load starter rules", apply_starter_pack(&plan, create_missing))` → close form → `Changed(Domains::CATEGORIES_RULES_TX)` → toast "Added N rules · categorized K transactions" with `undo: Some((action, …))`; N/K are the plan numbers the dialog showed; T1 untouched).
- `crates/financi/src/ui/categories/render.rs`: outline header button "Load starter rules" (new-category keeps the page's only primary, D12); in-page `inline_form` under the header (`cat:starter-form`) with the summary line "N rules · M new categories · categorizes K transactions", the checked "Create missing categories" checkbox, and Cancel/Load in macOS order (D8: no modal); Escape closes it like the new-category form.
- `crates/financi/src/ui/tests/imports/file_menu.rs`: menu guard updated (five → six File items, new action listed).
- `crates/financi/src/ui/tests/mod.rs`: import `LOAD_STARTER_RULES`.
- `crates/financi/src/ui/tests/categories/mod.rs`: register `mod starter_pack;`.

Note: this FIX round continued the interrupted attempt — the implementation was already in the worktree and matched the packet; this round verified it end-to-end (focused test + full gate green) and completed the report.
## Tests
- `load_starter_rules_confirms_and_applies` in `crates/financi/src/ui/tests/categories/starter_pack.rs`: header button opens the dialog with the summary line and the checkbox on by default; Load applies the plan as one undoable write (uncategorized rows drop to 0, rules appear), toast reports the plan's numbers with undo, form closes; Cancel closes; the form never survives a page switch.
- `the_file_menu_offers_all_six_actions` (renamed from five): the File menu carries the new item in order.
## Follow-ups
- None. (~202 inserted lines vs the ~120 estimate — the extra is the test file, which the packet required.)
