//! Parser registry guard rails (3.90): unique ids, at least one account
//! kind per parser, and an `institutions` row for every institution. A new
//! parser that breaks one of these turns the app's import flow into an
//! error or a panic, so catch it here instead.
//!
//! Also hosts the test-only preamble parser proving that `detect` sees the
//! whole file and can pick its header row (v1.5 trait widening).

use std::collections::HashSet;

use financi_core::{
    AccountKey, AccountKind, ParseError, RawFile, RawRecord, RawTransaction, RowHash,
    StatementParser, parse, read_raw_file, row_hash,
};

#[test]
fn registry_is_consistent() {
    let parsers = financi_parsers::all();
    assert!(!parsers.is_empty(), "the registry must have parsers");

    let mut ids: HashSet<&str> = HashSet::new();
    let mut institutions: HashSet<&str> = HashSet::new();
    for p in &parsers {
        assert!(ids.insert(p.id()), "duplicate parser id {:?}", p.id());
        assert!(
            !p.account_kinds().is_empty(),
            "parser {:?} has no account kinds: new_account_defaults \
             would have nothing to pick",
            p.id()
        );
        institutions.insert(p.institution());
    }

    // Every parser's institution must have a row in the institutions table
    // (seeded by 0001), or create_account rejects the import preview's
    // new-account defaults.
    let conn = financi_db::open_in_memory().expect("in-memory DB");
    let keys: HashSet<String> = conn
        .prepare("SELECT key FROM institutions")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<String>, _>>()
        .unwrap()
        .into_iter()
        .collect();
    for institution in institutions {
        assert!(
            keys.contains(institution),
            "parser institution {institution:?} has no row in the institutions table",
        );
    }
}

/// The display names live on the parsers (v1.5), not in a caller-side match:
/// the exact strings `flow::institution_label` used to return, so the import
/// preview tag and the account picker keep showing the same names (3.61).
#[test]
fn display_names_come_from_parsers() {
    let amex = financi_parsers::by_id("amex").expect("amex parser");
    assert_eq!(amex.display_name(), "American Express");
    let simplii = financi_parsers::by_id("simplii").expect("simplii parser");
    assert_eq!(simplii.display_name(), "Simplii Financial");
    // Every registered parser supplies its own name: nothing left to match.
    for p in financi_parsers::all() {
        assert!(
            !p.display_name().is_empty(),
            "parser {:?} has no display name",
            p.id()
        );
    }
}

/// A test-only export format whose header sits below two preamble lines:
/// proves `detect` receives the whole file and can pick its header row.
/// Deliberately not in `financi_parsers::all()`.
struct Preamble;

const HEADER: [&str; 3] = ["Date", "Description", "Amount"];

impl StatementParser for Preamble {
    fn id(&self) -> &'static str {
        "preamble-test"
    }

    fn institution(&self) -> &'static str {
        "amex"
    }

    fn display_name(&self) -> &'static str {
        "American Express"
    }

    fn account_kinds(&self) -> &'static [AccountKind] {
        &[AccountKind::Chequing]
    }

    fn detect(&self, file: &RawFile) -> Option<usize> {
        file.rows().position(|row| {
            row.len() == HEADER.len() && row.iter().zip(HEADER).all(|(h, e)| h.trim() == e)
        })
    }

    fn map(&self, record: &RawRecord) -> Result<RawTransaction, ParseError> {
        let line = record.file_line;
        let f = &record.fields;
        if f.len() != HEADER.len() {
            return Err(ParseError::FieldCount {
                line,
                expected: HEADER.len(),
                found: f.len(),
            });
        }
        let bad = |field: &'static str, value: &str| ParseError::BadValue {
            line,
            field,
            value: value.to_string(),
        };
        Ok(RawTransaction {
            posted_date: parse::date_mm_dd_yyyy(&f[0]).ok_or_else(|| bad("Date", &f[0]))?,
            processed_date: None,
            // One Amount column, positive = money out (Amex order): flip to
            // financi's sign.
            amount_cents: -parse::cents(&f[2]).ok_or_else(|| bad("Amount", &f[2]))?,
            original_currency: None,
            original_amount_cents: None,
            description_raw: f[1].clone(),
            merchant: Some(parse::merchant(&f[1])),
        })
    }

    fn row_hash(&self, account_key: &AccountKey, record: &RawRecord) -> RowHash {
        let fields: Vec<&[u8]> = record.raw_fields.iter().map(Vec::as_slice).collect();
        row_hash(account_key, &fields)
    }
}

#[test]
fn detect_skips_preamble_rows() {
    let bytes = std::fs::read("tests/fixtures/preamble/export.csv").unwrap();
    let file = read_raw_file(&bytes).expect("preamble fixture reads");

    // The header is not the first line: the parser reports the row it picked.
    let header = Preamble.detect(&file).expect("preamble format detected");
    assert_eq!(header, 2);
    assert_eq!(
        file.rows().nth(header).unwrap().join(","),
        HEADER.join(","),
        "row {header} is the header the parser chose"
    );

    // Rows after the chosen header parse with that layout.
    let txns: Vec<RawTransaction> = file
        .records
        .iter()
        .skip(header)
        .map(|r| Preamble.map(r).expect("row after the header maps"))
        .collect();
    assert_eq!(txns.len(), 2);
    assert_eq!(txns[0].posted_date, "2026-11-25");
    assert_eq!(txns[0].amount_cents, -450);
    assert_eq!(txns[0].merchant.as_deref(), Some("COFFEE SHOP"));
    assert_eq!(txns[1].posted_date, "2026-12-01");
    assert_eq!(txns[1].amount_cents, -150_000);

    // The parser hashes its own identity columns.
    let key = AccountKey("00000000-0000-4000-8000-0000000000f2".into());
    assert_eq!(
        Preamble.row_hash(&key, &file.records[header]).0,
        Preamble.row_hash(&key, &file.records[header]).0,
    );

    // No production parser claims a file whose first line is preamble.
    assert!(financi_parsers::detect(&file).is_none());
}
