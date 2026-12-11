# AGENTS.md

## Objective
Maintain a small, dependency-free, domain-neutral, error-recovering Rust search query parser.

## Source of truth
1. `docs/specification.md`
2. Accepted ADRs
3. README for usage
4. Tests and source

Proposed ADRs and prototype assumptions are not user-approved requirements.

## Repository map
- `src/lib.rs`: crate documentation and public API re-exports
- `src/types.rs`: public syntax types and diagnostics
- `src/parser.rs`: token decoding, parsing, and recovery
- `src/tests.rs`: query parser unit tests
- `src/date.rs`, `src/date/tests.rs`: explicitly invoked symbolic date extraction and tests
- `examples/basic.rs`: smoke example
- `examples/ratatui.rs`: interactive search and live parser inspection (dev-only UI dependencies)
- `docs/specification.md`: requirements and assumptions
- `docs/adrs`: architectural decisions

## Commands
- `cargo test`
- `cargo test --all-targets` (includes interactive example tests)
- `cargo run --example basic`
- `cargo fmt -- --check`

## Architecture boundaries
No schemas, domain validation, query execution, transport, async runtimes, or completion implementation. The query parser must remain date-unaware; only the explicitly invoked `date` module validates date syntax and extracts symbolic ranges. Do not resolve dates against a clock or implicit time zone. Preserve input order and byte spans. Recover valid terms even when neighboring input is malformed.

## Implementation conventions
Keep public types small and parsing deterministic. Prefer stdlib over dependencies. Keep UI dependencies under dev-dependencies; the library remains dependency-free. Avoid breaking the public API without review.
Document public types, variants, fields, and functions with Rustdoc, including byte-span semantics and recovery behavior where relevant. Keep module documentation current; use internal comments to explain non-obvious decisions rather than restating code.

## Verification expectations
Run tests, formatting, and demo before shipping; where Rust toolchain is unavailable, report as not verified. Run `python scripts/validate_handoff.py /mnt/data/squery` for repository contract.

## Known limitations and open questions
Operator variants beyond `:` and whether to preserve exact quoting/trivia are open. Partial nodes not currently produced.

## Next work
Verify in Rust-enabled environment; address recovered malformed input semantics after tests and consumer feedback.
