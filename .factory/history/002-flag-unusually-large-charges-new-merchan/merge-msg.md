Flag unusually large charges, new merchants, and FX/fee rows at import
time: detect_flags runs after transfer pairing with settings-backed
thresholds (3x merchant median, category median below 3 charges, fee
keyword list), idempotent via ON CONFLICT DO NOTHING, and undo-safe.
A one-time upgrade backfill covers the last 90 days (large and fx_fee
only; new-merchant flags come only from post-ship imports, per the
2026-11-28 decision). Adds a Flags page under Organize with an open-count
pill, grouped list, optimistic Dismiss / Looks right, dashboard row flag
icons, and a Flag thresholds settings section.
