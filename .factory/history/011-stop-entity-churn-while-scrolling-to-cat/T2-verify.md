Verdict: PASS

## AC check
- AC3: ✅ `queue_scroll_does_not_rebuild_items` (tests/queue.rs:959) seeds 2 000 groups,
  shows the page, asserts `DATALIST_SIZES_BUILT` grows exactly once, then wheels
  (asserting the offset actually moved — not tautological) plus an unrelated notify +
  redraw and asserts zero further builds. Removing the cache (or un-keying `.sizes`)
  makes `build_sizes` fire on the scroll frames and the final assert fails. Summary
  cache is keyed to the same `groups_gen` (queue.rs:649-658), exact
  `"{} transactions · {} merchants"` text and `queue:summary:` selector preserved
  (existing selector test passes). All three mutation sites bump gen — apply
  (queue.rs:172), categorize remove (510), rollback insert (548) — and the passing
  `categorize_removes_the_group_in_the_click_frame_and_rolls_back` (tests/queue.rs:116)
  is the regression net: a missed bump would render stale cached rows.
- AC4: ✅ `perf_queue_scrolls_at_scale` (perf.rs:284) is `#[ignore]`d with the template's
  release-suite tag, seeds `seed_queue_thousands(conn, 5_000)` + 30 parents × 10
  children in one `open_shell` closure, waits for load, `go_page(ToCategorize)`,
  12 wheels + timed frames, `report(..., FRAME)` (median asserted). Follows the
  perf_frames_while_interacting template. Compiles (gate); runtime budget runs in
  the release suite on demand — not executable via `factory test` here.
- AC5: ✅ `factory test crates/financi/src/ui/tests/queue.rs` PASS (pick, categorize,
  rule-pattern, Enter, rollback all in-file); full `factory gate --item 11 --task 2`
  PASS (format, lint, test).

## Findings
- [nit] whole diff: +263/-49 vs the packet's ~100-line budget; every line maps to a
  packet item (DataListCache, queue cache, perf test, counter test) and the
  `.sizes`→`.row_heights` rename at rules/render.rs:141 and rules/rows.rs:247 is
  forced by redefining `sizes` to take the cached `Rc` table — estimate artifact,
  not creep.
- [nit] `crates/financi/src/ui/queue.rs:649`: the summary cache has no counter of its
  own, so reverting just the summary memo would pass every test; the packet scoped
  the build counter to items/sizes, so acceptable.
- [nit] `crates/financi/src/ui/queue.rs:658-661`: `.unwrap_or_default()` is unreachable
  (the `if` above guarantees `Some`); a plain `expect` or binding would be clearer.

No blocking issues: cache invalidation is complete (grep shows no other `groups`
mutation), the render-time default size table preserves prior behavior for
callers that pass no table, and no debug leftovers (the counter is `#[cfg(test)]`).
