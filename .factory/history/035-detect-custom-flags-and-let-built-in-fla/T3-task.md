## Goal
Each built-in kind can be disabled.
## Read first (only these)
- `crates/financi-db/src/flags.rs:30-75`: setting keys, `Thresholds`, `thresholds`.
- `crates/financi-db/src/flags.rs (detect_kinds)`.
- `crates/financi-db/src/settings.rs` (`get`/`set`).
## Do
1. `pub const BUILTIN_KINDS: [&str; 3] = ["large", "new_merchant", "fx_fee"];` `pub fn builtin_flag_enabled(conn, kind) -> Result<bool>` (setting `flags.{kind}.enabled`, absent or anything but "0" = on) and `pub fn set_builtin_flag_enabled(conn, kind, on: bool) -> Result<()>` (refuse unknown kinds with `DbError::InvalidFlagRule`).
2. Read the three into `Thresholds` (`large_on`, `new_merchant_on`, `fx_fee_on`) in `thresholds()`; `detect_kinds` skips a kind that is off.
3. Re-export in `lib.rs`.
## Verify
- In `custom_tests.rs`: `switched_off_builtin_creates_no_flags` (turn `fx_fee` off, import a fee row via the `add_txn`+`detect_flags` path, assert no `fx_fee` flag; turn it on, a new import flags again), `builtin_defaults_on`.
## Constraints
- ≤60 changed lines.
