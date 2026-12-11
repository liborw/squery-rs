//! Domain-neutral, error-recovering query syntax parser.
//! Values are strings: there is no validation, type conversion, or execution.
//!
//! ```
//! let result = squery::parse("hello status:open author:");
//! assert_eq!(result.query.terms.len(), 2);
//! assert_eq!(result.diagnostics.len(), 1);
//! assert!(result.into_strict().is_err());
//! ```

pub mod date;

mod parser;
mod types;

pub use parser::parse;
pub use types::{
    Diagnostic, DiagnosticKind, Filter, Logical, LogicalOperator, Operator, ParseResult, Query,
    Severity, Term, Text,
};

#[cfg(test)]
mod tests;
