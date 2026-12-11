# squery

A dependency-free, platform-neutral Rust parser for GitHub-style search syntax. It extracts ordered free-text terms and field filters without interpreting their meaning. Incomplete input produces diagnostics while valid terms remain available.

## Quick start

```sh
cargo run --example basic
cargo test
```

```rust
let result = squery::parse("authentication status:open comments:>10 author:");
for filter in result.query.filters() {
    println!("{} {:?} {}", filter.field, filter.operator, filter.value);
}
assert_eq!(result.diagnostics.len(), 1); // author: incomplete
// For all-or-nothing consumers: result.into_strict()
```

## Interactive search example

Run in an interactive terminal:

```sh
cargo run --example ratatui
```

The header contains an always-focused search bar; the body displays parsed terms,
operators, values, negation flags, source spans, and diagnostics as you type.
Use Backspace to delete, Ctrl+U to clear, Up/Down to scroll results, and Esc or
Ctrl+C to quit. Editing is append-only, and Backspace removes one Unicode scalar
(not an entire grapheme cluster). The terminal is restored on exit and errors.
Ratatui and Crossterm are development-only dependencies; the library itself
remains dependency-free.

## Prototype scope

Supported: free text, double-quoted terms and values, backslash escaping, `field:value`, `field:=value`, `field:!=value`, `field:>value`, `field:>=value`, `field:<value`, `field:<=value`, `-field:value`; UTF-8 byte ranges, ordered terms and recoverable diagnostics.

Not supported: field validation, automatic type/date interpretation, completion, execution, boolean groups, custom grammar, server integration.

## AND / OR between filters

A single standalone `and` or `or` (case-insensitive) directly between valid filters
becomes `Term::Logical(Logical { operator: LogicalOperator::And | LogicalOperator::Or,
span })`. Only whitespace may surround the word in the gap. Quotes, escapes,
additional text, or omitted malformed filters prevent recognition.

```rust
let parsed = squery::parse("status:open AND is:draft");
assert!(matches!(parsed.query.terms[1], squery::Term::Logical(_)));
assert_eq!(parsed.query.text_string(), "");

let parsed = squery::parse("status:open and some text is:draft");
assert_eq!(parsed.query.text_string(), "and some text");
```

Leading/trailing words, such as `and status:open` or `status:open or`, remain text.
Chains preserve input order; the parser does not apply precedence, grouping, or
boolean evaluation. `filters()`, `text()`, and `text_string()` skip logical terms.
**API note:** exhaustive matches on `Term` must now handle `Term::Logical`.

## Optional date extraction

The dependency-free `date` module is opt-in by explicit invocation (no Cargo feature
flag). The query parser never detects date fields or interprets their values.

```rust
use squery::{date, parse};
let parsed = parse("created:>=@today-1w");
let range = date::extract(parsed.query.filters().next().unwrap())?;
assert!(range.start.unwrap().inclusive);
assert!(range.end.is_none());
Ok::<(), date::Error>(())
```

`date::parse()` independently accepts `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, `@today`,
and `@now`. Relative expressions optionally take a signed integer `d` (days) or
`w` (seven days) offset. Absolute expressions preserve year/month/day precision
and validate Gregorian dates in years `0001`–`9999`.

`DateRange` has optional `start`/`end` bounds; `None` means unbounded. Each bound
contains a typed `Boundary` and an `inclusive` flag. For a calendar period
`[s, e)`, `:` and `:=` produce `[s, e)`, `:>=` produces `[s, +∞)`, `:>` produces
`[e, +∞)`, `:<` produces `(-∞, s)`, and `:<=` produces `(-∞, e)`. For instant
`t`, these instead use `[t, t]`, `[t, +∞)`, `(t, +∞)`, `(-∞, t)`, and `(-∞, t]`.
All negated filters and `:!=` return errors, never unions.

Boundaries remain unresolved: consumers must supply a shared reference instant
and a time-zone policy. `Today` uses calendar-day arithmetic; day starts may have
different UTC offsets around daylight-saving changes. `Now` offsets mean exact
24-hour durations. No clock, implicit UTC, or system zone is used. No resolution
engine is included. Offsets use signed 64-bit day counts; arithmetic and required
period-end overflow return errors. Even one-sided comparisons require a
representable period end (so extracting `9999` fails, although parsing it succeeds).

## Architecture

`parse(&str) -> ParseResult` returns `Query { terms: Vec<Term> }` plus `Vec<Diagnostic>`. `Term` is `Text`, `Filter`, or `Logical`. `ParseResult::into_strict()` rejects queries with diagnostics. See `docs/specification.md` and `docs/adrs/`.

## Verification

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test` (including Rustdoc examples)
- `cargo test --all-targets` (including interactive example input/render tests)
- `cargo doc --no-deps`
- `cargo run --example basic`

The repository contract command `python scripts/validate_handoff.py /mnt/data/squery`
is currently blocked because the validator script is missing.

## Known limitations

Incomplete quoted/escaped tokens are omitted rather than represented as partial nodes. Unknown or malformed field shapes are treated as text, since the crate has no domain registry. Diagnostics distinguish incomplete syntax, not type errors. The default error severity for incomplete input is Warning; strict consumption rejects any diagnostic.
