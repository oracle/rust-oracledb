//-----------------------------------------------------------------------------
// Copyright (c) 2026, Oracle and/or its affiliates.
//
// This software is dual-licensed to you under the Universal Permissive License
// (UPL) 1.0 as shown at https://oss.oracle.com/licenses/upl and Apache License
// 2.0 as shown at http://www.apache.org/licenses/LICENSE-2.0. You may choose
// either license.
//
// If you elect to accept the software under the Apache License, Version 2.0,
// the following applies:
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//    https://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
//-----------------------------------------------------------------------------

//-----------------------------------------------------------------------------
// test_1100_timestamps()
//-----------------------------------------------------------------------------

mod common;

use common::conn;
use rstest::*;

#[rstest]
/// test binding and fetching OracleTimestamp
fn test_1200(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let new_date = oracledb::OracleTimestamp::new_date;
    let new_timestamp = oracledb::OracleTimestamp::new_timestamp;
    let options = vec![
        new_date(2025, 11, 21)?,
        new_timestamp(1987, 6, 15, 14, 38, 25, 123456789)?,
    ];
    for value in options {
        let cursor = conn.query("select :1 from dual", &[&value])?;
        for row in cursor {
            let row = row?;
            let fetched_value: oracledb::OracleTimestamp = row.get(0)?;
            assert_eq!(fetched_value, value);
        }
    }
    Ok(())
}

#[rstest]
/// test query with DATE
fn test_1201(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let cursor = conn.query(
        r#"
            select to_date('2025-10-31 09:46:25', 'YYYY-MM-DD HH24:MI:SS')
            from dual
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        let value: oracledb::OracleTimestamp = row.get(0)?;
        assert_eq!(value.to_string(), "2025-10-31T09:46:25");
    }
    Ok(())
}

#[rstest]
/// test query with TIMESTAMP
fn test_1202(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let cursor = conn.query(
        r#"
            select to_timestamp('2025-10-31 11:39:58.123456789',
                'YYYY-MM-DD HH24:MI:SS.FF9')
            from dual
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        let value: oracledb::OracleTimestamp = row.get(0)?;
        assert_eq!(value.to_string(), "2025-10-31T11:39:58.123456789");
    }
    Ok(())
}

#[rstest]
/// test query with TIMESTAMP WITH LOCAL TIME ZONE
fn test_1203(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let cursor = conn.query(
        r#"
            select cast(to_timestamp('2025-10-31 11:46:01.987654',
                'YYYY-MM-DD HH24:MI:SS.FF6') as timestamp with local time zone)
            from dual
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        let value: oracledb::OracleTimestamp = row.get(0)?;
        assert_eq!(value.to_string(), "2025-10-31T11:46:01.987654000Z");
    }
    Ok(())
}

#[rstest]
/// test query with TIMESTAMP WITH TIME ZONE
fn test_1204(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let cursor = conn.query(
        r#"
            select cast(to_timestamp_tz('2025-10-31 11:52:15.456 -06:00',
                'YYYY-MM-DD HH24:MI:SS.FF3 TZH:TZM')
                as timestamp with time zone)
            from dual
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        let value: oracledb::OracleTimestamp = row.get(0)?;
        assert_eq!(value.to_string(), "2025-10-31T17:52:15.456000000Z");
    }
    Ok(())
}

#[rstest]
/// test fetching null values for DATE/TIMESTAMP/TIMESTAMP TZ/TIMESTAMP LTZ
fn test_1205(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let cursor = conn.query(
        r#"
        select
            cast(null as date),
            cast(null as timestamp),
            cast(null as timestamp with local time zone),
            cast(null as timestamp with time zone)
        from dual
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        let v1: Option<oracledb::OracleTimestamp> = row.get(0)?;
        let v2: Option<oracledb::OracleTimestamp> = row.get(1)?;
        let v3: Option<oracledb::OracleTimestamp> = row.get(2)?;
        let v4: Option<oracledb::OracleTimestamp> = row.get(3)?;
        assert!(v1.is_none());
        assert!(v2.is_none());
        assert!(v3.is_none());
        assert!(v4.is_none());
    }
    Ok(())
}

#[rstest]
/// test timestamp fractional second boundaries
fn test_1206(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let row = conn.query_row(
        r#"
        select
            timestamp '2026-01-01 00:00:00.000000001',
            timestamp '2026-12-31 23:59:59.999999999'
        from dual
        "#,
        &[],
    )?;
    let low: oracledb::OracleTimestamp = row.get(0)?;
    let high: oracledb::OracleTimestamp = row.get(1)?;
    assert_eq!(low.nanoseconds(), 1);
    assert_eq!(high.nanoseconds(), 999_999_999);
    assert_eq!(high.second(), 59);
    Ok(())
}

#[rstest]
/// test supported DATE lower and upper year boundaries
fn test_1207(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let row = conn.query_row(
        r#"
        select
            date '0001-01-01',
            date '9999-12-31'
        from dual
        "#,
        &[],
    )?;
    let low: oracledb::OracleTimestamp = row.get(0)?;
    let high: oracledb::OracleTimestamp = row.get(1)?;
    assert!(!low.is_utc() && !high.is_utc());
    assert_eq!(low.to_string(), "0001-01-01T00:00:00");
    assert_eq!(high.to_string(), "9999-12-31T00:00:00");
    Ok(())
}

#[rstest]
/// test invalid DATE values return database errors
#[case("0000-01-01")]
#[case("10000-01-01")]
fn test_1208(
    conn: oracledb::Connection,
    #[case] value: &str,
) -> Result<(), oracledb::Error> {
    let sql = format!("select to_date('{value}', 'YYYY-MM-DD') from dual");
    let error = conn.query(&sql, &[]).unwrap_err();
    assert!(error.db_error_code().is_some());
    Ok(())
}

#[test]
/// Verifies timestamp components and display behavior without a database
/// connection.
fn test_1209() -> Result<(), oracledb::Error> {
    let timestamp = oracledb::OracleTimestamp::new_utc_timestamp(
        2026,
        9,
        3,
        14,
        5,
        6,
        123_456_789,
    )?;
    assert_eq!(timestamp.year(), 2026);
    assert_eq!(timestamp.month(), 9);
    assert_eq!(timestamp.day(), 3);
    assert_eq!(timestamp.hour(), 14);
    assert_eq!(timestamp.minute(), 5);
    assert_eq!(timestamp.second(), 6);
    assert_eq!(timestamp.nanoseconds(), 123_456_789);
    assert!(timestamp.is_utc());
    assert_eq!(timestamp.to_string(), "2026-09-03T14:05:06.123456789Z");
    Ok(())
}

#[rstest]
/// Verifies timestamp with time zone round trips successfully.
fn test_1210(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let timestamp = oracledb::OracleTimestamp::new_utc_timestamp(
        2026,
        10,
        28,
        21,
        19,
        32,
        987_654_321,
    )?;
    let row = conn.query_row("select :1 from dual", &[&timestamp])?;
    let fetched_timestamp: oracledb::OracleTimestamp = row.get(0)?;
    assert_eq!(timestamp, fetched_timestamp);
    Ok(())
}

#[rstest]
#[case::minimum_year(-4712, 1, 1)]
#[case::bc(-1, 12, 31)]
#[case::ad(1, 1, 1)]
#[case::maximum_year(9999, 12, 31)]
#[case::leap_year(2024, 2, 29)]
#[case::leap_century(2000, 2, 29)]
/// test valid dates and times are accepted by all timestamp constructors
fn test_1211(
    #[case] year: i16,
    #[case] month: u8,
    #[case] day: u8,
) -> Result<(), oracledb::Error> {
    let date = oracledb::OracleTimestamp::new_date(year, month, day)?;
    let timestamp = oracledb::OracleTimestamp::new_timestamp(
        year,
        month,
        day,
        23,
        59,
        59,
        999_999_999,
    )?;
    let utc_timestamp = oracledb::OracleTimestamp::new_utc_timestamp(
        year,
        month,
        day,
        23,
        59,
        59,
        999_999_999,
    )?;
    for value in [date, timestamp, utc_timestamp] {
        assert_eq!(value.year(), year);
        assert_eq!(value.month(), month);
        assert_eq!(value.day(), day);
    }
    assert_eq!(date.hour(), 0);
    assert_eq!(date.minute(), 0);
    assert_eq!(date.second(), 0);
    assert_eq!(date.nanoseconds(), 0);
    for value in [timestamp, utc_timestamp] {
        assert_eq!(value.hour(), 23);
        assert_eq!(value.minute(), 59);
        assert_eq!(value.second(), 59);
        assert_eq!(value.nanoseconds(), 999_999_999);
    }
    assert!(!date.is_utc());
    assert!(!timestamp.is_utc());
    assert!(utc_timestamp.is_utc());
    Ok(())
}

#[rstest]
#[case::below_minimum_year(-4713, 1, 1)]
#[case::above_maximum_year(10000, 1, 1)]
#[case::year_zero(0, 1, 1)]
#[case::february_30(2026, 2, 30)]
#[case::non_leap_year(2026, 2, 29)]
#[case::non_leap_century(1900, 2, 29)]
#[case::april_31(2026, 4, 31)]
#[case::month_zero(2026, 0, 1)]
#[case::month_13(2026, 13, 1)]
#[case::month_overflow(2026, u8::MAX, 1)]
#[case::day_zero(2026, 1, 0)]
#[case::day_overflow(2026, 1, u8::MAX)]
/// test invalid dates are rejected by all timestamp constructors
fn test_1212(#[case] year: i16, #[case] month: u8, #[case] day: u8) {
    let results = [
        oracledb::OracleTimestamp::new_date(year, month, day),
        oracledb::OracleTimestamp::new_timestamp(
            year, month, day, 12, 0, 0, 1,
        ),
        oracledb::OracleTimestamp::new_utc_timestamp(
            year, month, day, 12, 0, 0, 1,
        ),
    ];
    for result in results {
        let error = result.unwrap_err();
        assert!(matches!(error.kind(), oracledb::ErrorKind::OutOfRange(_)));
    }
}

#[rstest]
#[case::hour(24, 0, 0, 0)]
#[case::minute(0, 60, 0, 0)]
#[case::second(0, 0, 60, 0)]
#[case::nanoseconds(0, 0, 0, 1_000_000_000)]
#[case::hour_overflow(u8::MAX, 0, 0, 0)]
#[case::minute_overflow(0, u8::MAX, 0, 0)]
#[case::second_overflow(0, 0, u8::MAX, 0)]
#[case::nanoseconds_overflow(0, 0, 0, u32::MAX)]
/// test invalid times are rejected by naive and UTC timestamp constructors
fn test_1213(
    #[case] hour: u8,
    #[case] minute: u8,
    #[case] second: u8,
    #[case] nanoseconds: u32,
) {
    let results = [
        oracledb::OracleTimestamp::new_timestamp(
            2026,
            1,
            1,
            hour,
            minute,
            second,
            nanoseconds,
        ),
        oracledb::OracleTimestamp::new_utc_timestamp(
            2026,
            1,
            1,
            hour,
            minute,
            second,
            nanoseconds,
        ),
    ];
    for result in results {
        let error = result.unwrap_err();
        assert!(matches!(error.kind(), oracledb::ErrorKind::OutOfRange(_)));
    }
}

#[rstest]
#[case(-4712)]
#[case(-1)]
#[case(1)]
#[case(9999)]
/// test Jiff conversions preserve numeric years and fractional seconds
fn test_1214(#[case] year: i16) -> Result<(), oracledb::Error> {
    let value =
        jiff::civil::DateTime::new(year, 1, 2, 3, 4, 5, 123_456_789).unwrap();
    let timestamp = oracledb::OracleTimestamp::try_from(value)?;
    assert_eq!(timestamp.year(), year);
    assert!(!timestamp.is_utc());
    assert_eq!(jiff::civil::DateTime::try_from(timestamp)?, value);
    Ok(())
}

#[rstest]
#[case::below_minimum(-4713)]
#[case::year_zero(0)]
/// test Jiff dates with unsupported Oracle years are rejected
fn test_1215(#[case] year: i16) {
    let value = jiff::civil::DateTime::new(year, 1, 1, 0, 0, 0, 0).unwrap();
    let error = oracledb::OracleTimestamp::try_from(value).unwrap_err();
    assert!(matches!(error.kind(), oracledb::ErrorKind::OutOfRange(_)));
}

#[cfg(feature = "chrono")]
#[rstest]
#[case(-4712)]
#[case(-1)]
#[case(1)]
#[case(9999)]
/// test optional Chrono conversions preserve the numeric year
fn test_1216(#[case] year: i16) -> Result<(), oracledb::Error> {
    let value = chrono::NaiveDate::from_ymd_opt(year.into(), 1, 2)
        .unwrap()
        .and_hms_nano_opt(3, 4, 5, 123_456_789)
        .unwrap();
    let timestamp = oracledb::OracleTimestamp::try_from(value)?;
    assert_eq!(timestamp.year(), year);
    assert!(!timestamp.is_utc());
    assert_eq!(chrono::NaiveDateTime::try_from(timestamp)?, value);
    Ok(())
}

#[cfg(feature = "chrono")]
#[rstest]
#[case::below_minimum(-4713, 0)]
#[case::year_zero(0, 0)]
#[case::above_maximum(10000, 0)]
#[case::year_overflow(100000, 0)]
#[case::leap_second(2026, 1_000_000_000)]
/// test Chrono conversions cannot bypass Oracle timestamp validation
fn test_1217(#[case] year: i32, #[case] nanoseconds: u32) {
    let value = chrono::NaiveDate::from_ymd_opt(year, 1, 1)
        .unwrap()
        .and_hms_nano_opt(0, 0, 59, nanoseconds)
        .unwrap();
    let error = oracledb::OracleTimestamp::try_from(value).unwrap_err();
    assert!(matches!(error.kind(), oracledb::ErrorKind::OutOfRange(_)));
}
