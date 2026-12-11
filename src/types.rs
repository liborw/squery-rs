//! Public syntax values and diagnostics; all spans use original-input UTF-8 byte offsets.

use std::ops::Range;

/// Recoverable terms from a query, in input order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    /// Terms in their original order.
    pub terms: Vec<Term>,
}
impl Query {
    /// Iterate over filters in input order, skipping text and logical operators.
    pub fn filters(&self) -> impl Iterator<Item = &Filter> {
        self.terms.iter().filter_map(|term| match term {
            Term::Filter(f) => Some(f),
            _ => None,
        })
    }
    /// Join decoded free-text values in input order with a single space between terms.
    /// Returns an empty string when there are no text terms; non-text terms are skipped.
    pub fn text_string(&self) -> String {
        self.text()
            .map(|text| text.value.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Iterate over free-text terms in input order, skipping filters and logical operators.
    pub fn text(&self) -> impl Iterator<Item = &Text> {
        self.terms.iter().filter_map(|term| match term {
            Term::Text(t) => Some(t),
            _ => None,
        })
    }
}

/// A free-text term, structured filter, or logical operator between filters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// Decoded free text.
    Text(Text),
    /// A field, operator, and uninterpreted value.
    Filter(Filter),
    /// A standalone AND/OR directly between two filters; no precedence is applied.
    Logical(Logical),
}

/// A logical operator in the ordered term stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logical {
    /// Case-insensitively recognized operator.
    pub operator: LogicalOperator,
    /// UTF-8 byte range of the original operator word.
    pub span: Range<usize>,
}

/// Logical syntax recognized only between directly neighboring filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalOperator {
    /// Both neighboring filters, written `and` in any ASCII case.
    And,
    /// Either neighboring filter, written `or` in any ASCII case.
    Or,
}

/// Free text with quotes removed and backslash escapes decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// Decoded text, not the original source spelling.
    pub value: String,
    /// UTF-8 byte range in the original input, including quotes and escapes.
    pub span: Range<usize>,
}

/// A syntactic filter; field names and values are not domain-validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// Field name as written.
    pub field: String,
    /// Comparison syntax, without evaluating the value.
    pub operator: Operator,
    /// Decoded value, with quotes, escapes, and operator prefixes removed.
    pub value: String,
    /// Whether the filter has a leading `-`.
    pub negated: bool,
    /// UTF-8 byte range of the entire filter in the original input.
    pub span: Range<usize>,
}

/// Recognized operator syntax following a field's colon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    /// `:` without an explicit comparison prefix.
    Match,
    /// `:=`.
    Eq,
    /// `:!=`.
    Ne,
    /// `:>`.
    Gt,
    /// `:>=`.
    Ge,
    /// `:<`.
    Lt,
    /// `:<=`.
    Le,
}

/// Recovered syntax together with any problems encountered during parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    /// Successfully recovered terms.
    pub query: Query,
    /// Problems in input order; malformed terms are omitted from the query.
    pub diagnostics: Vec<Diagnostic>,
}
impl ParseResult {
    /// Return true only when there are no diagnostics, including warnings.
    pub fn is_valid(&self) -> bool {
        self.diagnostics.is_empty()
    }

    /// Consume the result, returning the query only when no diagnostics exist.
    ///
    /// # Errors
    /// Returns all diagnostics, including warnings, discarding the recovered query.
    pub fn into_strict(self) -> Result<Query, Vec<Diagnostic>> {
        if self.diagnostics.is_empty() {
            Ok(self.query)
        } else {
            Err(self.diagnostics)
        }
    }
}

/// Importance of a parsing diagnostic. The parser currently emits warnings only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Recoverable malformed input.
    Warning,
    /// An error reported by a producer of diagnostics.
    Error,
}

/// Reason a malformed term was omitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// A recognized filter has no value after its operator.
    IncompleteFilter,
    /// A double-quoted section has no closing quote.
    UnterminatedQuote,
    /// A final backslash has no following character to escape.
    TrailingEscape,
}

/// A syntax problem located in the original input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The syntax problem encountered.
    pub kind: DiagnosticKind,
    /// Importance of the problem.
    pub severity: Severity,
    /// UTF-8 byte range of the problem in the original input.
    pub span: Range<usize>,
}
