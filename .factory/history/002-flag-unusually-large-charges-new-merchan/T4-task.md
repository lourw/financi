## Goal
The *Flags* page (AC6, AC7): open flags in a `DataList` grouped by kind, a sidebar open-count pill, optimistic Dismiss / Looks right, a "Show dismissed" toggle. T3 has landed: `list_flags` / `set_flag_status` / `open_flag_count` (`financi-db`) and `Domain::Flags` / `Domains::FLAGS` (`catalog.rs`) are in.
## Read first (only these; use the line ranges)
- `crates/financi/src/ui/transfers.rs:1-105`: page-entity skeleton (struct, `DEPENDS`, `apply`, `new`) — closest template
- `crates/financi/src/ui/transfers.rs:216-337`: the `toast` helper and `reviews_section` — grouped `DataList` (`DataItem::Group` headers, `.cells`, `.actions` buttons)
- `crates/financi/src/ui/transfers.rs:435-513`: `Render` — empty-state panel, `page_header`, root key context
- `crates/financi/src/ui/queue.rs:496-504,545-552`: the 3.84 optimistic pattern — row leaves in the click's frame, back at its index when the write fails (`categorize_merchant`)
- `crates/financi-db/src/flags.rs:297-374`: `FlagRow`, `list_flags(conn, status)`, `set_flag_status(conn, id, status)`, `open_flag_count(conn)` (T3)
- `crates/financi/src/ui/catalog.rs:146-153,195-198,205-225,605-632,727-791`: section bits, `sections_for` (the Flags "until it lands (T4)" arm), `Snapshot`, `fresh`/`merge`, `load_sections` — where flag data joins the shared model
- `crates/financi/src/ui/sidebar.rs:134-170`: the Transfers count pill and the *Organize* item list
- `crates/financi/src/ui/mod.rs:97-128,210-215,466-501,571-579,640-656,888-889`: `Page` + `content_id`, the per-page Escape bindings, `Shell` fields + render match, page construction, `PageEvent` subscriptions, `go_page` visibility
- `docs/ui-conventions.md:336-344,536-543`: the sidebar/navigation text and the Transfers page paragraph (the style for the new paragraph)
## Do
- `crates/financi/src/ui/flags.rs` — `FlagsPage`, a `PageEntity` with `DEPENDS = Domains::FLAGS`; `new(db, writes_blocked, catalog, cx)` like `TransfersPage::new`, and both actions refuse while `writes_blocked` (transfers.rs:117-121).
  - `apply()` copies `snap.flags` (added below) into the page; the page also keeps `show_dismissed: bool`, surviving `apply`. Render filters: `open` always, `dismissed` only with the toggle, `confirmed` never.
  - One `DataList` grouped by kind — header per kind only when non-empty, order `large` → "Unusually large", `new_merchant` → "New merchant", `fx_fee` → "FX and fees" (stable per-kind group id); columns Date (Fixed 110), Merchant (`ListCell::text`, Flex), Amount (Fixed 120, right, `flow::money`), Reason (Flex, `detail` in muted foreground).
  - Row actions Dismiss / Looks right (`.ghost().xsmall()` buttons like `reviews_section`'s): remove the row from the page's own list in the click's frame, then `on_db` (NOT `on_db_undoable` — flag writes are not undo-journaled, flags.rs:350-353) with `set_flag_status(id, "dismissed" / "confirmed")`; success → toast "Dismissed." / "Confirmed." through the transfers `toast` helper (`undo: None`) + `cx.emit(PageEvent::Changed(Domains::FLAGS))`; failure → put the row back at its index + error toast.
  - Header: `page_header("Flags", "<open count> to review", [Switch "Show dismissed"])`; empty state "No flags yet." on selector `flags:empty`; key context `"Flags"`.
- `crates/financi/src/ui/catalog.rs` — flags join the shared snapshot (that is what the Flags "until T4" arm waits for): `Snapshot.flags: Vec<FlagRow>`; `S_FLAGS = 1 << 7` and `S_ALL` → `0xFF` (146-153); `sections_for`'s Flags arm → `s |= S_FLAGS`; `load_sections` records `"list_flags"` and runs `list_flags(c, None)?` (all statuses; the page filters); `merge` copies the bit; `applied_gen` (271, 315) and `fresh`'s loop (605-613) grow 7 → 8; drop `#[allow(dead_code)]` on `Domains::FLAGS` (100-104); add a `**page** Flags` row to the doc table (28-42).
- `crates/financi/src/ui/sidebar.rs` — Flags item after Transfers under *Organize* (161-170), `IconName::Flag` (bundled), pill = open `snap.flags` count with the same suffix builder as the Transfers pill (134-156), hidden at 0.
- `crates/financi/src/ui/mod.rs` — `mod flags;` (10-21) + `use self::flags::*;` (23-31); `Page::Flags` after `Transfers`; `"page-flags"` in `content_id`; `KeyBinding::new("escape", Cancel, Some("Flags"))` (210-215); `Shell` field + construction right after `transfers` (571-579) + render-match arm + a `cx.subscribe_in` for its `PageEvent`s (640-656) + `go_page` `set_visible` (888-889).
- `crates/financi-db/src/seed.rs` — `seed()` inserts a few flags on seeded rows before its `Ok(SeedSummary` return (262): one `large` on an outsized charge, one `new_merchant`, one `fx_fee` (direct `INSERT INTO flags`, per the spec's dev-seed note).
- Docs: a **Flags.** paragraph after the Transfers one (`ui-conventions.md:543`) — grouped by kind, Date / Merchant / Amount / muted Reason, Dismiss + Looks right (optimistic), *Show dismissed*, the pill counts open flags; add *Flags* to the nav list at `:339`.
## Verify
- `crates/financi/src/ui/tests/flags.rs` (new; add `mod flags;` to the list at `ui/tests/mod.rs:47-59`), using the shared helpers (`open_shell`, `seed_txn`, `wait_until`, `wait_idle`, `click`, `paints`); seed account + import + rows, then insert flags directly (style: `crates/financi-db/src/flags/tests.rs:587-594`):
  - `flags_page_lists_seed_flags` — the page shows the seeded flags grouped by kind; the pill's source (`snap.flags` open count) matches the seed.
  - `dismiss_removes_row_and_lowers_pill` — click `flags:dismiss:{id}`; after `wait_idle` the row does not paint and the open count dropped.
  - `show_dismissed_brings_it_back` — dismiss one, flip the toggle, the row paints again.
- Adding `Page::Flags` breaks two shared tests: the exhaustive `expect` match in `page_switches_paint_only_the_current_page` (`ui/tests/mod.rs:1096-1103` — add `Page::Flags => vec!["page:page-flags"]`, the page to the walk and to `PAINTED`) and the selector walk (`PAGE_NAMESPACES`, `:486-504` — add `"flags"`).
- The full reload now also runs `list_flags`; teach the query-list test that counts the full reload's queries (`ui/tests/catalog.rs:92-119`).
- Full gate.
## Constraints
- ~170 changed lines.
- Pages never run list queries of their own and the sidebar pill never defers: the page renders from `apply(snap)`, the pill from `snap` (`ui/page.rs:1-35`).
- Flag writes: `on_db`, toast `undo: None` (022; flags.rs:350-353), refused while `writes_blocked`.
- Selectors follow `page:thing[:id]` in the `flags` namespace: `flags:list`, `flags:row:{id}`, `flags:group:{kind}`, `flags:dismiss:{id}`, `flags:confirm:{id}`, `flags:show-dismissed`.
## Assumptions
- DECIDED: flag data rides the shared `Catalog` snapshot (new `S_FLAGS` section) — `ui/page.rs:1-35` forbids page-run queries and the pill must read the snapshot; T3 left the `sections_for` Flags arm for exactly this.
- DECIDED: `list_flags(c, None)` loads every status once and "Show dismissed" filters locally, so the toggle costs no query.
- DECIDED: toasts "Dismissed." / "Confirmed.", header summary "<N> to review", empty state "No flags yet." — the Transfers page's wording.
