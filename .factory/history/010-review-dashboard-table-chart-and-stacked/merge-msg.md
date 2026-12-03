Narrow each dock panel's DashboardChanges subscription to the bits it
paints (table drops SELECTION et al.) and cache the chart and stacked
panels' derived bar data on a change generation so unrelated repaints
read the cache instead of rebuilding rows and slices.

Move the table's load-more in-flight guard into the delegate (has_more
gate + loading_more mirror released on apply, dismiss and full load) so
near-bottom frames never spawn per-frame append tasks; add a spawn-
counter test and an ignored perf_table_pages_at_scale that scrolls three
pages at LARGE scale. Also pin DashboardState::today() under cfg(test)
to stop calendar drift in date-relative fixtures.
