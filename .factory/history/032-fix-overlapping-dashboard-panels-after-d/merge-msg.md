Grow a dashboard row to its panels' minimum heights after a panel move.

Dropping a panel's title on another panel's content half could stack two
panels into a row whose saved height was below their summed minimums, so
the panel frames overflowed the row and overlapped each other. The
authoritative (non-drag) branch of apply_row_resize now raises every row
to its subtree_min, letting the dock's scroll content grow by the
difference while the rows below keep their heights; startup flex layout
is left untouched. Adds a regression test for the 1200x720 stack drop
and documents the rule in the dock conventions.
