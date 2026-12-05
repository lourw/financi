Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/flags.rs` (new): `FlagsPage`, a `PageEntity` with `DEPENDS = Domains::FLAGS`; renders from `snap.flags` (apply copies the snapshot; `show_dismissed` survives it). One `DataList` grouped by kind (Unusually large → New merchant → FX and fees, header per non-empty kind, stable per-kind group ids), columns Date 110 / Merchant flex / Amount 120 right `flow::money` / Reason muted `detail`. Dismiss / Looks right (`ghost` `xsmall`) remove the row in the click's frame and write via `on_db` (not undoable, `undo: None` toasts "Dismissed." / "Confirmed.") + `PageEvent::Changed(Domains::FLAGS)`; failure re-inserts at the saved index. `page_header("Flags", "<N> to review", [Switch "Show dismissed"])`, `flags:empty` "No flags yet.", key context `"Flags"`. Refuses writes while `writes_blocked`.
- `crates/financi/src/ui/catalog.rs`: `Snapshot.flags: Vec<FlagRow>`; `S_FLAGS = 1 << 7`, `S_ALL` → `0xFF`; `sections_for`'s Flags arm → `S_FLAGS`; `load_sections` records `list_flags` and runs `list_flags(c, None)`; `merge` copies the bit; `applied_gen`/`fresh` 7 → 8; dropped `#[allow(dead_code)]` on `Domains::FLAGS`; doc table gained the **page** Flags row.
- `crates/financi/src/ui/sidebar.rs`: *Flags* item after Transfers under *Organize* (`IconName::Flag`), pill = open `snap.flags` count with the Transfers suffix builder, hidden at 0.
- `crates/financi/src/ui/mod.rs`: `mod flags;` + `use self::flags::*;`, `Page::Flags` + `"page-flags"`, Escape binding for the `"Flags"` context, `Shell` field + construction + render arm + `PageEvent` subscription + `go_page` visibility.
- `crates/financi-db/src/seed.rs`: dev-seed inserts three open flags (one per kind) on seeded rows before `Ok(SeedSummary)`.
- `docs/ui-conventions.md`: **Flags.** paragraph after Transfers; *Flags* added to the nav list.
- This round (fix): finished the interrupted attempt's tail — the seed block rewrite, rustfmt drift in `seed.rs`/`tests/flags.rs`, and the clippy `mut` on the seed's flag-insert closure.
## Tests
- `flags_page_lists_seed_flags` in `crates/financi/src/ui/tests/flags.rs`: page lists the three seeded flags grouped by kind in fixed order; the pill's snapshot source counts 3.
- `dismiss_removes_row_and_lowers_pill`: with the writer blocked (`block_worker`), the click's frame already lacks the row (deterministic optimistic window); after `wait_idle` the row does not paint, the open count dropped, toast "Dismissed." with no undo.
- `show_dismissed_brings_it_back`: dismissing then flipping the toggle repaints the row; the pill is unchanged.
- Shared tests taught about the new page/section: `page_switches_paint_only_the_current_page` (Page::Flags + `page:page-flags` in the walk/PAINTED), `PAGE_NAMESPACES` gained `"flags"`, `a_full_reload_loads_every_section` gained `list_flags` (ten queries).
## Follow-ups
- `FlagsPage::new` takes `&Entity<Catalog>` (Transfers takes it by value); kept as-is from the in-progress attempt, a harmless deviation from the packet's wording.
- With *Show dismissed* off, a database whose only flags are dismissed shows "No flags yet." — the packet ties the empty state to the visible rows, so this reads as intended.
