detect now receives the whole RawFile and returns the index of the
header row it picks, so formats with preamble lines can find their
header below the first row (RawFile::rows, header_only for sniffing
callers). StatementParser gains display_name(), replacing the match
in flow::institution_label so new institutions carry their own name.

Amex/Simplii row_hash inputs are untouched; fixture hashes unchanged.
