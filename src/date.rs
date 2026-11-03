//! Optional, explicitly invoked date interpretation; the query parser never calls this module.
//!
//! Calendar periods use half-open timestamp intervals. Relative boundaries require an
//! application-provided reference instant and time-zone policy; no clock or zone is read here.
//! Resolve all boundaries against the same reference. Calendar-day starts can have different
//! UTC offsets across daylight-saving transitions; a `Now` day is always exactly 24 hours.
//!
//! ```
//! use squery::{date, parse};
//! let query = parse("created:>=@today-1w");
//! let range = date::extract(query.query.filters().next().unwrap())?;
//! assert!(range.start.unwrap().inclusive);
//! assert!(range.end.is_none());
//! # Ok::<(), date::Error>(())
//! ```

use crate::{Filter, Operator};
use std::fmt;

/// Gregorian calendar date, restricted to years 1 through 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarDate {
    /// Gregorian year.
    pub year: u16,
    /// Month, 1 through 12.
    pub month: u8,
    /// Day of the month, starting at 1.
    pub day: u8,
}

/// Original precision of an absolute expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// Entire calendar year.
    Year,
    /// Entire calendar month.
    Month,
    /// Entire calendar day.
    Day,
}

/// Parsed date syntax, without consulting a clock or time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateExpr {
    /// A calendar period beginning on `date`, preserving input precision.
    Absolute {
        /// First calendar date of the period.
        date: CalendarDate,
        /// Precision supplied by the input.
        precision: Precision,
    },
    /// Calendar day relative to today in the consumer's chosen zone.
    Today {
        /// Signed calendar-day offset; weeks are normalized to seven days.
        days: i64,
    },
    /// Instant relative to a single consumer-supplied reference instant.
    Now {
        /// Signed count of exact 24-hour durations; weeks normalize to seven days.
        days: i64,
    },
}

/// Typed timestamp boundary, not a formatted date string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    /// Start of an absolute calendar date in the consumer's selected zone.
    Date(CalendarDate),
    /// Start of a calendar day relative to today in the consumer's selected zone.
    Today {
        /// Signed calendar-day offset.
        days: i64,
    },
    /// Reference instant plus an exact duration.
    Now {
        /// Signed count of exact 24-hour durations.
        days: i64,
    },
}

/// One endpoint of a timestamp range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    /// Calendar-day start or exact instant, awaiting consumer resolution.
    pub value: Boundary,
    /// Whether timestamps equal to this endpoint are included.
    pub inclusive: bool,
}

/// One continuous timestamp range. `None` endpoints are unbounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRange {
    /// Lower endpoint, or negative infinity.
    pub start: Option<Bound>,
    /// Upper endpoint, or positive infinity.
    pub end: Option<Bound>,
}

/// Date interpretation failures, separate from query syntax diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Unrecognized date or relative-expression syntax.
    InvalidSyntax,
    /// Invalid Gregorian date or year outside 1 through 9999.
    InvalidDate,
    /// An offset or required endpoint exceeds the representable limits.
    Overflow,
    /// Inequality requires exclusion rather than one continuous range.
    UnsupportedOperator,
    /// Negated filters are not supported, regardless of their operator.
    UnsupportedNegation,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSyntax => "invalid date expression syntax",
            Self::InvalidDate => "invalid Gregorian date (supported years: 0001–9999)",
            Self::Overflow => "date offset or range endpoint overflow",
            Self::UnsupportedOperator => "date inequality cannot produce one continuous range",
            Self::UnsupportedNegation => "negated date filters are unsupported",
        })
    }
}
impl std::error::Error for Error {}

/// Parse `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, or `@today`/`@now` with an optional
/// signed integer `d` or `w` offset. Absolute precision is retained.
///
/// # Errors
/// Returns invalid syntax, invalid date, or offset overflow errors. Range endpoint
/// overflow is checked separately during extraction, so `9999` can be parsed.
pub fn parse(input: &str) -> Result<DateExpr, Error> {
    for (prefix, today) in [("@today", true), ("@now", false)] {
        if let Some(suffix) = input.strip_prefix(prefix) {
            let days = if suffix.is_empty() {
                0
            } else {
                parse_offset(suffix)?
            };
            return Ok(if today {
                DateExpr::Today { days }
            } else {
                DateExpr::Now { days }
            });
        }
    }
    let precision = match input.len() {
        4 => Precision::Year,
        7 => Precision::Month,
        10 => Precision::Day,
        _ => return Err(Error::InvalidSyntax),
    };
    if !input.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    }) {
        return Err(Error::InvalidSyntax);
    }
    let year = input[..4].parse().map_err(|_| Error::InvalidSyntax)?;
    let month = if input.len() >= 7 {
        input[5..7].parse().map_err(|_| Error::InvalidSyntax)?
    } else {
        1
    };
    let day = if input.len() == 10 {
        input[8..10].parse().map_err(|_| Error::InvalidSyntax)?
    } else {
        1
    };
    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > month_days(year, month) {
        return Err(Error::InvalidDate);
    }
    Ok(DateExpr::Absolute {
        date: CalendarDate { year, month, day },
        precision,
    })
}

fn parse_offset(input: &str) -> Result<i64, Error> {
    let bytes = input.as_bytes();
    if bytes.len() < 3
        || !matches!(bytes[0], b'+' | b'-')
        || !bytes[1..bytes.len() - 1].iter().all(u8::is_ascii_digit)
        || !matches!(bytes[bytes.len() - 1], b'd' | b'w')
    {
        return Err(Error::InvalidSyntax);
    }
    let amount: i64 = input[..input.len() - 1]
        .parse()
        .map_err(|_| Error::Overflow)?;
    amount
        .checked_mul(if bytes[bytes.len() - 1] == b'w' { 7 } else { 1 })
        .ok_or(Error::Overflow)
}

fn month_days(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn period_end(mut date: CalendarDate, precision: Precision) -> Result<CalendarDate, Error> {
    match precision {
        Precision::Year => date.year += 1,
        Precision::Month => {
            date.month += 1;
        }
        Precision::Day => {
            date.day += 1;
            if date.day > month_days(date.year, date.month) {
                date.day = 1;
                date.month += 1;
            }
        }
    }
    if date.month > 12 {
        date.month = 1;
        date.year += 1;
    }
    if date.year > 9999 {
        return Err(Error::Overflow);
    }
    Ok(date)
}

/// Interpret an explicitly selected filter as a single date range, ignoring its field name.
/// `Match` and `Eq` select the expression; comparisons select the corresponding side.
/// Period `>` starts inclusively at the next period; period `<=` ends exclusively there.
/// Instant comparisons preserve the usual strict/non-strict inclusivity.
///
/// # Errors
/// Rejects all negation and `Ne` operators, malformed expressions, and overflowing
/// endpoints. Both endpoints of a period must be representable even for comparisons.
pub fn extract(filter: &Filter) -> Result<DateRange, Error> {
    if filter.negated {
        return Err(Error::UnsupportedNegation);
    }
    if filter.operator == Operator::Ne {
        return Err(Error::UnsupportedOperator);
    }
    let (start, end, instant) = match parse(&filter.value)? {
        DateExpr::Absolute { date, precision } => (
            Boundary::Date(date),
            Boundary::Date(period_end(date, precision)?),
            false,
        ),
        DateExpr::Today { days } => (
            Boundary::Today { days },
            Boundary::Today {
                days: days.checked_add(1).ok_or(Error::Overflow)?,
            },
            false,
        ),
        DateExpr::Now { days } => (Boundary::Now { days }, Boundary::Now { days }, true),
    };
    let lower = |value, inclusive| Some(Bound { value, inclusive });
    let upper = lower;
    Ok(match filter.operator {
        Operator::Match | Operator::Eq => DateRange {
            start: lower(start, true),
            end: upper(end, instant),
        },
        Operator::Ge => DateRange {
            start: lower(start, true),
            end: None,
        },
        Operator::Gt => DateRange {
            start: lower(end, !instant),
            end: None,
        },
        Operator::Lt => DateRange {
            start: None,
            end: upper(start, false),
        },
        Operator::Le => DateRange {
            start: None,
            end: upper(end, instant),
        },
        Operator::Ne => return Err(Error::UnsupportedOperator),
    })
}

#[cfg(test)]
mod tests;
