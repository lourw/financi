## Problem
Parsers only see the header row, so a bank export with preamble lines can't be detected,
and institution display names are hard-coded in `flow::format_label`. v1.5 widens the
trait so new institutions can be added. (Old task 10.1. Old task 10.2, the next
institution, needs a real export sample from the user first and is not queued here.)

## Acceptance criteria
- **AC1**: `detect` receives the `&RawFile` (header and first records), and a parser can skip preamble rows and pick its header row; a fixture with two preamble lines is detected and parsed by a test-only parser
- **AC2**: each parser supplies its institution's display name, replacing the match in `flow::format_label`
- **AC3**: existing Amex and Simplii parser tests and fixture hashes pass unchanged (their `row_hash` inputs don't change)

## Out of scope
- Adding a new institution's parser (needs a real sample; never commit it)
- Revisiting Simplii Visa's assumed format

## Assumptions
- After merging, re-run the opt-in real-sample check from `CLAUDE.md` by hand.
