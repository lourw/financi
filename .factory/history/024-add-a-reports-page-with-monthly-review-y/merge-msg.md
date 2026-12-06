Add a Reports page (new Insights sidebar section) with two tabs.
Monthly review shows a month's totals, spend vs the trailing 6-month
average, the five biggest category changes, new merchants and the ten
largest expenses; Year in review shows a category x month grid with
Total and delta-vs-last-year columns plus top merchants, exportable as
CSV or self-contained HTML via a save dialog. The dashboard Summary
gains a "vs last year" option adding a pinned delta column computed
from the same filters shifted twelve months back. Backed by new
financi_db::reports queries; ui-conventions documents both views.
