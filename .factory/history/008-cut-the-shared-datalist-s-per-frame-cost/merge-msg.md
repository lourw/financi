Compute DataList item/size tables once per item set: pages hand in a
cached Rc<Vec<DataItem>>/sizes through a fingerprinted DataListCache, so
a pure scroll rebuilds nothing (proven by a test build counter). Hover
row actions now build only for the hovered row (headers unchanged) with
the width still reserved, and per-row ids move to ElementId tuples with
lazy debug selectors to cut per-frame allocations. Adds the ignored
perf_datalist_scrolls_100k budget test plus its ×10 debug coverage, and
seeds AllTime ranges so fixture-importing page tests survive date rot.
