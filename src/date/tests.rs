use super::*;

fn extract_value(value: &str, operator: Operator) -> Result<DateRange, Error> {
    extract(&Filter {
        field: "date".into(),
        operator,
        value: value.into(),
        negated: false,
        span: 0..0,
    })
}

fn date(year: u16, month: u8, day: u8) -> Boundary {
    Boundary::Date(CalendarDate { year, month, day })
}

fn bound(value: Boundary, inclusive: bool) -> Option<Bound> {
    Some(Bound { value, inclusive })
}

#[test]
fn period_comparisons() {
    let start = date(2026, 3, 1);
    let end = date(2026, 4, 1);
    for (op, lower, upper) in [
        (Operator::Match, bound(start, true), bound(end, false)),
        (Operator::Eq, bound(start, true), bound(end, false)),
        (Operator::Ge, bound(start, true), None),
        (Operator::Gt, bound(end, true), None),
        (Operator::Lt, None, bound(start, false)),
        (Operator::Le, None, bound(end, false)),
    ] {
        assert_eq!(
            extract_value("2026-03", op),
            Ok(DateRange {
                start: lower,
                end: upper
            })
        );
    }
}

#[test]
fn instant_comparisons() {
    let t = Boundary::Now { days: 0 };
    for (op, lower, upper) in [
        (Operator::Match, bound(t, true), bound(t, true)),
        (Operator::Eq, bound(t, true), bound(t, true)),
        (Operator::Ge, bound(t, true), None),
        (Operator::Gt, bound(t, false), None),
        (Operator::Lt, None, bound(t, false)),
        (Operator::Le, None, bound(t, true)),
    ] {
        assert_eq!(
            extract_value("@now", op),
            Ok(DateRange {
                start: lower,
                end: upper
            })
        );
    }
}

#[test]
fn precision_and_calendar_transitions() {
    for (input, start, end, precision) in [
        ("2026", date(2026, 1, 1), date(2027, 1, 1), Precision::Year),
        (
            "2026-03",
            date(2026, 3, 1),
            date(2026, 4, 1),
            Precision::Month,
        ),
        (
            "2026-03-15",
            date(2026, 3, 15),
            date(2026, 3, 16),
            Precision::Day,
        ),
        (
            "2026-12",
            date(2026, 12, 1),
            date(2027, 1, 1),
            Precision::Month,
        ),
        (
            "2026-12-31",
            date(2026, 12, 31),
            date(2027, 1, 1),
            Precision::Day,
        ),
        (
            "2024-02-28",
            date(2024, 2, 28),
            date(2024, 2, 29),
            Precision::Day,
        ),
        (
            "2024-02-29",
            date(2024, 2, 29),
            date(2024, 3, 1),
            Precision::Day,
        ),
        (
            "2000-02-29",
            date(2000, 2, 29),
            date(2000, 3, 1),
            Precision::Day,
        ),
        (
            "1900-02-28",
            date(1900, 2, 28),
            date(1900, 3, 1),
            Precision::Day,
        ),
        (
            "2026-04-30",
            date(2026, 4, 30),
            date(2026, 5, 1),
            Precision::Day,
        ),
        ("0001", date(1, 1, 1), date(2, 1, 1), Precision::Year),
    ] {
        let Boundary::Date(calendar) = start else {
            unreachable!()
        };
        assert_eq!(
            parse(input),
            Ok(DateExpr::Absolute {
                date: calendar,
                precision
            })
        );
        assert_eq!(
            extract_value(input, Operator::Match),
            Ok(DateRange {
                start: bound(start, true),
                end: bound(end, false)
            })
        );
    }
}

#[test]
fn relative_expressions_are_symbolic() {
    for (suffix, days) in [
        ("", 0),
        ("-1w", -7),
        ("+2d", 2),
        ("-3d", -3),
        ("+2w", 14),
        ("+0d", 0),
    ] {
        assert_eq!(
            parse(&format!("@today{suffix}")),
            Ok(DateExpr::Today { days })
        );
        assert_eq!(parse(&format!("@now{suffix}")), Ok(DateExpr::Now { days }));
        assert_eq!(
            extract_value(&format!("@today{suffix}"), Operator::Match),
            Ok(DateRange {
                start: bound(Boundary::Today { days }, true),
                end: bound(Boundary::Today { days: days + 1 }, false),
            })
        );
        assert_eq!(
            extract_value(&format!("@now{suffix}"), Operator::Match),
            Ok(DateRange {
                start: bound(Boundary::Now { days }, true),
                end: bound(Boundary::Now { days }, true),
            })
        );
    }
    assert_eq!(
        extract_value("@today", Operator::Ge).unwrap().start,
        bound(Boundary::Today { days: 0 }, true)
    );
    assert_eq!(
        extract_value("@today-1w", Operator::Lt).unwrap().end,
        bound(Boundary::Today { days: -7 }, false)
    );
}

#[test]
fn invalid_dates_and_syntax() {
    for input in [
        "2026-13",
        "2026-00",
        "2026-02-30",
        "2025-02-29",
        "1900-02-29",
        "2026-04-31",
        "2026-01-00",
        "0000",
    ] {
        assert_eq!(parse(input), Err(Error::InvalidDate), "{input}");
    }
    for input in [
        "",
        "@today-",
        "@now+",
        "@today-3x",
        "@unknown",
        "2026-03-15-extra",
        "2026-3",
        " 2026",
        "2026 ",
        "@today1d",
        "@today--1d",
        "@today+1.5d",
        "@NOW",
        "@now+1d+2d",
        "ééééé",
        "２０２６",
    ] {
        assert_eq!(parse(input), Err(Error::InvalidSyntax), "{input}");
    }
}

#[test]
fn limits_and_overflow() {
    for input in ["9999", "9999-12", "9999-12-31"] {
        assert!(parse(input).is_ok());
        assert_eq!(extract_value(input, Operator::Match), Err(Error::Overflow));
    }
    assert!(extract_value("9999-12-30", Operator::Match).is_ok());
    for input in [
        "@today+9223372036854775808d",
        "@now-9223372036854775809d",
        "@now+9223372036854775807w",
    ] {
        assert_eq!(parse(input), Err(Error::Overflow));
    }
    assert_eq!(
        parse("@now-9223372036854775808d"),
        Ok(DateExpr::Now { days: i64::MIN })
    );
    assert_eq!(
        extract_value("@today+9223372036854775807d", Operator::Match),
        Err(Error::Overflow)
    );
    assert!(extract_value("@now+9223372036854775807d", Operator::Match).is_ok());
}

#[test]
fn parsed_filter_integration_and_rejections() {
    let parsed = crate::parse("created:>=@today-1w status:open");
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(
        extract(parsed.query.filters().next().unwrap()),
        Ok(DateRange {
            start: bound(Boundary::Today { days: -7 }, true),
            end: None,
        })
    );
    for query in ["date:!=2026", "date:!=2026-03", "date:!=@now"] {
        let parsed = crate::parse(query);
        assert_eq!(
            extract(parsed.query.filters().next().unwrap()),
            Err(Error::UnsupportedOperator)
        );
    }
    for op in [":", ":=", ":!=", ":>", ":>=", ":<", ":<="] {
        let parsed = crate::parse(&format!("-date{op}2026"));
        assert_eq!(
            extract(parsed.query.filters().next().unwrap()),
            Err(Error::UnsupportedNegation)
        );
    }
    assert!(std::error::Error::source(&Error::InvalidSyntax).is_none());
    assert!(!Error::InvalidDate.to_string().is_empty());
}
