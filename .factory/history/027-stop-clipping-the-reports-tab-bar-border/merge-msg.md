The Reports tab bar wrapper sat in a flex column without flex_none, so it
could shrink below the TabBar's natural height and clip the tab borders.
The Year body's scroll container was a div() (flex-row by default), which
broke the flex_1/min_h_0 column chain and let the year grid panel hang
past the viewport.

Add flex_none to the tabs wrapper and switch the Year scroll container to
v_flex. New regression test reports_tabs_paint_unclipped checks tab bounds
inside the wrapper on both tabs and the grid panel inside the Year body.
