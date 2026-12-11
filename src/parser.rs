//! Token decoding, syntax recognition, and recovery.

use crate::{
    Diagnostic, DiagnosticKind, Filter, Logical, LogicalOperator, Operator, ParseResult, Query,
    Severity, Term, Text,
};

/// Parse all recoverable terms; return diagnostics without discarding other terms.
/// An incomplete term is omitted, never converted to free text.
/// Standalone, unquoted/unescaped AND/OR words (case-insensitive) directly between
/// valid filters become logical terms; all other occurrences remain text.
/// Spans are UTF-8 byte ranges into the original input.
pub fn parse(input: &str) -> ParseResult {
    let mut result = ParseResult {
        query: Query::default(),
        diagnostics: Vec::new(),
    };
    let mut chars = input.char_indices().peekable();
    while let Some(&(start, ch)) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        let mut decoded = String::new();
        let mut colon = None;
        let mut quote_start = None;
        let mut trailing_escape = None;
        let mut end = start;
        while let Some(&(pos, ch)) = chars.peek() {
            if quote_start.is_none() && ch.is_whitespace() {
                break;
            }
            chars.next();
            end = pos + ch.len_utf8();
            match ch {
                '"' => {
                    if quote_start.is_some() {
                        quote_start = None;
                    } else {
                        quote_start = Some(pos);
                    }
                }
                '\\' => {
                    if let Some((at, escaped)) = chars.next() {
                        decoded.push(escaped);
                        end = at + escaped.len_utf8();
                    } else {
                        trailing_escape = Some(pos);
                        break;
                    }
                }
                ':' if quote_start.is_none() => {
                    if colon.is_none() {
                        colon = Some(decoded.len());
                    }
                    decoded.push(ch);
                }
                _ => decoded.push(ch),
            }
        }
        if let Some(pos) = trailing_escape {
            result.diagnostics.push(Diagnostic {
                kind: DiagnosticKind::TrailingEscape,
                severity: Severity::Warning,
                span: pos..end,
            });
            continue;
        }
        if let Some(pos) = quote_start {
            result.diagnostics.push(Diagnostic {
                kind: DiagnosticKind::UnterminatedQuote,
                severity: Severity::Warning,
                span: pos..end,
            });
            continue;
        }
        let negated = decoded.starts_with('-');
        let body = if negated { &decoded[1..] } else { &decoded };
        if let Some(colon_pos) = colon.and_then(|p| p.checked_sub(usize::from(negated))) {
            if let Some((field, rhs)) = body.get(..colon_pos).zip(body.get(colon_pos + 1..)) {
                if valid_field(field) {
                    let (operator, value) = operator_and_value(rhs);
                    if value.is_empty() {
                        result.diagnostics.push(Diagnostic {
                            kind: DiagnosticKind::IncompleteFilter,
                            severity: Severity::Warning,
                            span: start..end,
                        });
                    } else {
                        result.query.terms.push(Term::Filter(Filter {
                            field: field.into(),
                            operator,
                            value: value.into(),
                            negated,
                            span: start..end,
                        }));
                    }
                    continue;
                }
            }
        }
        result.query.terms.push(Term::Text(Text {
            value: decoded,
            span: start..end,
        }));
    }
    let terms = &mut result.query.terms;
    for index in 1..terms.len().saturating_sub(1) {
        let (Term::Filter(left), Term::Text(text), Term::Filter(right)) =
            (&terms[index - 1], &terms[index], &terms[index + 1])
        else {
            continue;
        };
        // Check source gaps so omitted malformed tokens cannot create false adjacency.
        if !input[left.span.end..text.span.start]
            .chars()
            .all(char::is_whitespace)
            || !input[text.span.end..right.span.start]
                .chars()
                .all(char::is_whitespace)
        {
            continue;
        }
        let word = &input[text.span.clone()];
        let operator = if word.eq_ignore_ascii_case("and") {
            LogicalOperator::And
        } else if word.eq_ignore_ascii_case("or") {
            LogicalOperator::Or
        } else {
            continue;
        };
        terms[index] = Term::Logical(Logical {
            operator,
            span: text.span.clone(),
        });
    }
    result
}
fn valid_field(field: &str) -> bool {
    let mut bytes = field.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z'))
        && bytes.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}
fn operator_and_value(rhs: &str) -> (Operator, &str) {
    for (prefix, op) in [
        ("!=", Operator::Ne),
        (">=", Operator::Ge),
        ("<=", Operator::Le),
        ("=", Operator::Eq),
        (">", Operator::Gt),
        ("<", Operator::Lt),
    ] {
        if let Some(value) = rhs.strip_prefix(prefix) {
            return (op, value);
        }
    }
    (Operator::Match, rhs)
}
