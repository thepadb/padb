//! Partial Dates: dates known only to year, month or day precision. See ADR 0010.

use std::borrow::Cow;
use std::fmt;

use laravel::prelude::*;
use laravel::time::civil::Date;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

/// How much of a Partial Date is known. See ADR 0010.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatePrecision {
    Year,
    Month,
    Day,
}

/// A date known only to year, month or day precision, read and written as reduced-precision ISO 8601, never padded. See ADR 0010.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum PartialDate {
    Year(u16),
    Month(u16, u8),
    Day(u16, u8, u8),
}

impl JsonSchema for PartialDate {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("PartialDate")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "A Partial Date at year, month or day precision (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`), never padded.",
            "pattern": "^[0-9]{4}(-[0-9]{2}(-[0-9]{2})?)?$"
        })
    }
}

impl PartialDate {
    /// Reads `YYYY`, `YYYY-MM` or `YYYY-MM-DD`, refusing any other form and dates that do not exist.
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('-').collect();
        let date = match parts[..] {
            [year] => Self::Year(number(year, 4)?),
            [year, month] => Self::Month(number(year, 4)?, number(month, 2)?.try_into().ok()?),
            [year, month, day] => Self::Day(
                number(year, 4)?,
                number(month, 2)?.try_into().ok()?,
                number(day, 2)?.try_into().ok()?,
            ),
            _ => return None,
        };
        date.exists().then_some(date)
    }

    fn exists(self) -> bool {
        let (year, month, day) = match self {
            Self::Year(year) => (year, 1, 1),
            Self::Month(year, month) => (year, month, 1),
            Self::Day(year, month, day) => (year, month, day),
        };
        year >= 1 && (1..=12).contains(&month) && day >= 1 && day <= days_in(year, month)
    }

    /// Whether every day this could be is before every day `other` could be; false when they're too coarse to tell. See ADR 0010.
    pub fn is_before(self, other: Self) -> bool {
        let parts = |date| match date {
            Self::Year(year) => (year, None, None),
            Self::Month(year, month) => (year, Some(month), None),
            Self::Day(year, month, day) => (year, Some(month), Some(day)),
        };
        let (year, month, day) = parts(self);
        let (other_year, other_month, other_day) = parts(other);
        if year != other_year {
            return year < other_year;
        }
        match (month.zip(other_month), day.zip(other_day)) {
            (Some((month, other)), _) if month != other => month < other,
            (Some(_), Some((day, other))) => day < other,
            _ => false,
        }
    }

    /// The first day the Partial Date could be, as a calendar `Date`, and its precision; how the database stores it. See ADR 0010.
    pub fn to_stored(self) -> (Date, DatePrecision) {
        match self {
            Self::Year(year) => (
                Date::new(year as i16, 1, 1).expect("validated PartialDate"),
                DatePrecision::Year,
            ),
            Self::Month(year, month) => (
                Date::new(year as i16, month as i8, 1).expect("validated PartialDate"),
                DatePrecision::Month,
            ),
            Self::Day(year, month, day) => (
                Date::new(year as i16, month as i8, day as i8).expect("validated PartialDate"),
                DatePrecision::Day,
            ),
        }
    }

    /// The Partial Date the database stores as `first_day` and `precision`, which its CHECKs keep canonical.
    pub fn from_stored(first_day: Date, precision: DatePrecision) -> Option<Self> {
        let year = u16::try_from(first_day.year()).ok()?;
        let month = u8::try_from(first_day.month()).ok()?;
        let day = u8::try_from(first_day.day()).ok()?;
        let date = match precision {
            DatePrecision::Year => Self::Year(year),
            DatePrecision::Month => Self::Month(year, month),
            DatePrecision::Day => Self::Day(year, month, day),
        };
        date.exists().then_some(date)
    }

    /// The Partial Date stored as `first_day` and `precision`, or none when both are null. See ADR 0010.
    pub fn read_stored(first_day: Option<Date>, precision: Option<DatePrecision>) -> Option<Self> {
        let (Some(first_day), Some(precision)) = (first_day, precision) else {
            return None;
        };
        Self::from_stored(first_day, precision)
    }
}

/// `text` as a number if it is exactly `digits` ASCII digits.
fn number(text: &str, digits: usize) -> Option<u16> {
    (text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn days_in(year: u16, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    }
}

impl fmt::Display for PartialDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Year(year) => write!(f, "{year:04}"),
            Self::Month(year, month) => write!(f, "{year:04}-{month:02}"),
            Self::Day(year, month, day) => write!(f, "{year:04}-{month:02}-{day:02}"),
        }
    }
}

impl TryFrom<String> for PartialDate {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or_else(|| {
            format!("{text:?} is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD")
        })
    }
}

impl From<PartialDate> for String {
    fn from(date: PartialDate) -> Self {
        date.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_before_others_only_when_precise_enough_to_tell() {
        let before = |a: &str, b: &str| {
            PartialDate::parse(a)
                .unwrap()
                .is_before(PartialDate::parse(b).unwrap())
        };
        assert!(before("2024", "2025-01-01"));
        assert!(before("2025-09", "2025-10"));
        assert!(before("2025-09-30", "2025-10"));
        assert!(before("2025-10-01", "2025-10-02"));
        assert!(!before("2025", "2025-10-02"));
        assert!(!before("2025-10", "2025-10-02"));
        assert!(!before("2025-10-02", "2025-10-02"));
        assert!(!before("2025-11", "2025-10"));
    }

    #[test]
    fn stored_dates_read_back_as_saved() {
        for text in ["2022", "2022-11", "2022-11-06", "0001", "2024-02-29"] {
            let date = PartialDate::parse(text).unwrap();
            let (first_day, precision) = date.to_stored();
            assert_eq!(PartialDate::from_stored(first_day, precision), Some(date));
            assert_eq!(date.to_string(), text);
        }
    }
}
