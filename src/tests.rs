use super::*;
use std::ops::Range;
#[test]
fn mixed_and_ordered() {
    let result = parse("fix status:open more comments:>10 -is:draft created:>=2026-01-01");
    assert!(result.is_valid());
    assert_eq!(result.query.terms.len(), 6);
    assert_eq!(result.query.text().count(), 2);
    let filters: Vec<_> = result.query.filters().collect();
    assert_eq!(filters.len(), 4);
    assert_eq!(filters[1].operator, Operator::Gt);
    assert_eq!(filters[1].value, "10");
    assert!(filters[2].negated);
    assert_eq!(filters[3].operator, Operator::Ge);
}
#[test]
fn text_string_joins_decoded_text_and_skips_filters() {
    for (input, expected) in [
        ("", ""),
        ("status:open", ""),
        ("hello", "hello"),
        ("fix status:open more", "fix more"),
        (
            r#"žlutý "two words" escaped\ space"#,
            "žlutý two words escaped space",
        ),
        (r#""" hello """#, " hello "),
    ] {
        assert_eq!(parse(input).query.text_string(), expected);
    }
}

#[test]
fn recovery_and_strict() {
    let result = parse("status:open comments:> author:alice");
    assert_eq!(result.query.filters().count(), 2);
    assert_eq!(result.diagnostics[0].kind, DiagnosticKind::IncompleteFilter);
    assert!(result.into_strict().is_err());
}
#[test]
fn quotes_escapes_and_utf8() {
    let s = "žlutý author:\"Jane Doe\" \\\"quoted\\\"";
    let parsed = parse(s);
    assert!(parsed.is_valid());
    assert_eq!(parsed.query.text().next().unwrap().value, "žlutý");
    assert_eq!(parsed.query.filters().next().unwrap().value, "Jane Doe");
    assert_eq!(parsed.query.terms[0].span(), 0..7);
}
#[test]
fn malformed_quote_does_not_destroy_previous_terms() {
    let result = parse("status:open author:\"unfinished");
    assert_eq!(result.query.filters().count(), 1);
    assert_eq!(
        result.diagnostics[0].kind,
        DiagnosticKind::UnterminatedQuote
    );
}
#[test]
fn explicit_operators() {
    for (input, expected) in [
        ("a:=b", Operator::Eq),
        ("a:!=b", Operator::Ne),
        ("a:<b", Operator::Lt),
        ("a:<=b", Operator::Le),
    ] {
        assert_eq!(
            parse(input).query.filters().next().unwrap().operator,
            expected
        );
    }
}
impl Term {
    fn span(&self) -> Range<usize> {
        match self {
            Term::Text(t) => t.span.clone(),
            Term::Filter(f) => f.span.clone(),
        }
    }
}
