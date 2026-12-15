Adds storage for user-defined flag rules so custom detections can be
configured rather than hard-coded.

Migration 0010 creates flag_rules (case-insensitively unique name,
positive min_amount_cents, optional category/merchant/account filters,
enabled flag) and rebuilds flags with a nullable rule_id and 'custom'
kind, preserving every existing flag row and keying uniqueness per rule.

New financi_db::flag_rules module provides create/update/enable/delete
and list (alphabetical), refusing duplicate names and non-positive
amounts; deleting a rule cascades to its flags.
