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
fn logical_words_between_filters_preserve_order_and_spans() {
    let input = "žlutý status:open aNd -is:draft\tOR\ncomments:>10 tail";
    let parsed = parse(input);
    assert!(parsed.is_valid());
    assert_eq!(parsed.query.filters().count(), 3);
    assert_eq!(parsed.query.text_string(), "žlutý tail");
    assert_eq!(parsed.query.terms.len(), 7);
    for (index, word, operator) in [
        (2, "aNd", LogicalOperator::And),
        (4, "OR", LogicalOperator::Or),
    ] {
        let start = input.find(word).unwrap();
        assert_eq!(
            parsed.query.terms[index],
            Term::Logical(Logical {
                operator,
                span: start..start + word.len(),
            })
        );
        assert_eq!(&input[parsed.query.terms[index].span()], word);
    }
    for word in ["and", "AND", "And", "or", "OR", "oR"] {
        let parsed = parse(&format!("a:1 {word} b:2"));
        assert!(matches!(parsed.query.terms[1], Term::Logical(_)));
        assert_eq!(parsed.query.text_string(), "");
    }
}

#[test]
fn logical_words_outside_direct_filter_gaps_remain_text() {
    for (input, expected) in [
        ("and", "and"),
        ("or", "or"),
        ("and a:1", "and"),
        ("a:1 or", "or"),
        ("and a:1 or", "and or"),
        ("a:1 and extra b:2", "and extra"),
        ("a:1 extra or b:2", "extra or"),
        ("a:1 and or b:2", "and or"),
        ("a:1 and and b:2", "and and"),
        (r#"a:1 "and" b:2"#, "and"),
        (r#"a:1 "or" b:2"#, "or"),
        (r#"a:1 a\nd b:2"#, "and"),
        (r#"a:1 o\r b:2"#, "or"),
        (r#"a:1 ""and b:2"#, "and"),
        ("a:1 and, b:2", "and,"),
        ("a:1 android b:2", "android"),
        ("a:1 or :invalid", "or :invalid"),
        ("a:1 and missing: b:2", "and"),
        ("a:1 missing: or b:2", "or"),
        ("a:1 and b:", "and"),
    ] {
        let parsed = parse(input);
        assert_eq!(parsed.query.text_string(), expected, "{input}");
        assert!(
            !parsed
                .query
                .terms
                .iter()
                .any(|term| matches!(term, Term::Logical(_))),
            "{input}"
        );
    }
    let parsed = parse("a:and b:or");
    assert_eq!(parsed.query.filters().count(), 2);
    assert_eq!(parsed.query.terms.len(), 2);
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
            Term::Logical(logical) => logical.span.clone(),
        }
    }
}
