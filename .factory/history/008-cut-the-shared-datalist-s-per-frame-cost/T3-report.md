Status: done
Gate: PASS (format, lint, test)
## Changed
- `crates/financi/src/ui/tests/perf.rs`: added the 008 AC4 guard.
  - `PerfListHost` test host view: a shared `DataList` with 4 text
    columns (Fixed 110 / Flex / Fixed 120 Right / Fixed 140) plus the
    90 px actions column; items and sizes are built once through
    `DataListCache`, fingerprinted by row count, and handed to
    `DataList::new` + `DataList::sizes`, so wheeling reuses both `Rc`s
    and the timed span measures only the list's per-frame cost (the
    T1 cached-items/sizes API).
  - `open_perf_list` (opens the host window over an empty shell so
    gpui-kit is initialized, settles) and `wheel_list` (wheel −400 px
    at (700, 700), time the frame each wheel draws).
  - `perf_datalist_scrolls_100k`: ignored with the template's exact
    attribute text; 100 000 rows, 12 wheels of −400 px,
    `report("frame while wheeling 100 000 list rows", .., FRAME)`.
  - `debug_frame_budgets`: appended the 10 000-row list variant —
    `wheel_list(.., 3)` reported at `FRAME * 10` — and extended its
    doc comment. (112 insertions, 1 change; tests only.)
## Tests
- `perf_datalist_scrolls_100k` in `crates/financi/src/ui/tests/perf.rs`:
  the 100 k-row shared-list wheel stays under the 16 ms median budget.
- `debug_frame_budgets` (now also covers the 10 k-row list): the CI net
  fails on a DataList scroll-cost regression at ×10 budget; runs in the
  full gate test suite and passes.
- `factory test crates/financi/src/ui/tests/perf.rs`: PASS.
- `factory gate --item 8 --task 3`: PASS (format, lint, test).
## Follow-ups
- NOT RUN, blocked by sandbox: the packet's "run the ignored test in
  release locally once and paste the median" — this builder's shell
  permission list denies `cargo` directly (only `factory test`/`gate`,
  which never pass `--release`/`--ignored`), so the release median is
  not pasted. The operator can run:
  `cargo test --release -p financi --bin financi --features financi-db/dev-seed -- ui::tests::perf::perf_datalist_scrolls_100k --ignored --nocapture`
  The same code path is asserted (×10 budget) by `debug_frame_budgets`,
  which the gate ran green.
- The host uses the T1/T2 APIs as the pages will (`DataListCache`
  fingerprint = row count); pages adopting the cache keep their own
  fingerprints — no widget changes were needed or made.
