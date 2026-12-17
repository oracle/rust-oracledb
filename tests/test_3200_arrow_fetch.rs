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
// test_3200_arrow_fetch()
//-----------------------------------------------------------------------------

#![cfg(feature = "arrow")]

mod common;

use arrow_array::Array;
use arrow_array::Decimal128Array;
use arrow_array::Float64Array;
use arrow_array::Int8Array;
use arrow_array::Int16Array;
use arrow_array::Int32Array;
use arrow_array::Int64Array;
use arrow_array::IntervalMonthDayNanoArray;
use arrow_array::LargeBinaryArray;
use arrow_array::LargeStringArray;
use arrow_array::StringArray;
use arrow_array::TimestampMicrosecondArray;
use arrow_array::TimestampMillisecondArray;
use arrow_array::TimestampNanosecondArray;
use arrow_array::TimestampSecondArray;
use arrow_schema::DataType;
use arrow_schema::IntervalUnit;
use arrow_schema::TimeUnit;
use rstest::*;

use common::conn;

#[rstest]
/// test fetching query results as Arrow record batches
fn test_3200(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let batch = conn.query_arrow(
        r#"
        select
            cast(1 as number(10, 0)) as ID,
            cast('first' as varchar2(30)) as NOTE,
            cast(1.5 as binary_double) as AMOUNT
        from dual
        union all
        select
            cast(2 as number(10, 0)) as ID,
            cast(null as varchar2(30)) as NOTE,
            cast(2.5 as binary_double) as AMOUNT
        from dual
        union all
        select
            cast(3 as number(10, 0)) as ID,
            cast('third' as varchar2(30)) as NOTE,
            cast(3.5 as binary_double) as AMOUNT
        from dual
        order by ID
        "#,
        oracledb::BindParameters::default(),
    )?;
    assert_eq!(batch.num_rows(), 3);
    let ids = batch.column(0).as_any().downcast_ref::<Int64Array>().unwrap();
    let notes =
        batch.column(1).as_any().downcast_ref::<StringArray>().unwrap();
    let amounts =
        batch.column(2).as_any().downcast_ref::<Float64Array>().unwrap();
    assert_eq!(
        batch
            .schema()
            .field(0)
            .metadata()
            .get("oracle.type-name")
            .map(String::as_str),
        Some("NUMBER(10)")
    );
    assert_eq!(
        batch
            .schema()
            .field(1)
            .metadata()
            .get("oracle.type-name")
            .map(String::as_str),
        Some("VARCHAR2(30)")
    );
    assert_eq!(
        batch
            .schema()
            .field(2)
            .metadata()
            .get("oracle.type-name")
            .map(String::as_str),
        Some("BINARY_DOUBLE")
    );
    assert_eq!(ids.values(), &[1, 2, 3]);
    assert_eq!(notes.value(0), "first");
    assert!(notes.is_null(1));
    assert_eq!(notes.value(2), "third");
    assert_eq!(amounts.values(), &[1.5, 2.5, 3.5]);
    Ok(())
}

#[rstest]
/// test fetching CLOB, BLOB, and NCLOB values and nulls as large Arrow arrays
fn test_3201(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3201",
        "id number(10), c_text clob, c_bytes blob, c_ntext nclob",
    )?;
    let text = "arrow clob value".to_string();
    let bytes = b"arrow blob value".to_vec();
    let nclob_text = "NCLOB Unicode: 日本語 🦀";
    conn.execute(
        "insert into test_3201 values (:1, :2, :3, :4)",
        &[&1, &text, &bytes, &nclob_text],
    )?;
    conn.execute("insert into test_3201 (id) values (2)", &[])?;

    let batch = conn.query_arrow(
        "select id, c_text, c_bytes, c_ntext from test_3201 order by id",
        oracledb::BindParameters::default(),
    )?;

    assert_eq!(batch.num_rows(), 2);
    assert_eq!(batch.schema().field(1).data_type(), &DataType::LargeUtf8);
    assert_eq!(batch.schema().field(2).data_type(), &DataType::LargeBinary);
    assert_eq!(batch.schema().field(3).data_type(), &DataType::LargeUtf8);
    assert_eq!(
        batch
            .column(1)
            .as_any()
            .downcast_ref::<LargeStringArray>()
            .unwrap()
            .value(0),
        text
    );
    assert_eq!(
        batch
            .column(2)
            .as_any()
            .downcast_ref::<LargeBinaryArray>()
            .unwrap()
            .value(0),
        bytes.as_slice()
    );
    let nclob_values =
        batch.column(3).as_any().downcast_ref::<LargeStringArray>().unwrap();
    assert_eq!(nclob_values.value(0), nclob_text);
    assert!(batch.column(1).is_null(1));
    assert!(batch.column(2).is_null(1));
    assert!(nclob_values.is_null(1));
    Ok(())
}

#[rstest]
/// test requested Arrow fetch mappings for Oracle NUMBER columns
fn test_3202(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let batch = conn.query_arrow(
        r#"
        select
            cast(1 as number(2, 0)) as C_INT8,
            cast(2 as number(4, 0)) as C_INT16,
            cast(3 as number(9, 0)) as C_INT32,
            cast(4 as number(18, 0)) as C_INT64,
            cast(123.45 as number(10, 2)) as C_DECIMAL,
            cast(9.25 as number) as C_FLOAT
        from dual
        "#,
        oracledb::BindParameters::default(),
    )?;

    assert_eq!(
        batch.column(0).as_any().downcast_ref::<Int8Array>().unwrap().value(0),
        1
    );
    assert_eq!(
        batch
            .column(1)
            .as_any()
            .downcast_ref::<Int16Array>()
            .unwrap()
            .value(0),
        2
    );
    assert_eq!(
        batch
            .column(2)
            .as_any()
            .downcast_ref::<Int32Array>()
            .unwrap()
            .value(0),
        3
    );
    assert_eq!(
        batch
            .column(3)
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap()
            .value(0),
        4
    );
    let decimals =
        batch.column(4).as_any().downcast_ref::<Decimal128Array>().unwrap();
    assert_eq!(decimals.value(0), 12345);
    assert_eq!(decimals.precision(), 10);
    assert_eq!(decimals.scale(), 2);
    assert_eq!(
        batch
            .column(5)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap()
            .value(0),
        9.25
    );
    assert_eq!(
        batch
            .schema()
            .field(4)
            .metadata()
            .get("oracle.type-name")
            .map(String::as_str),
        Some("NUMBER(10,2)")
    );
    assert_eq!(
        batch
            .schema()
            .field(5)
            .metadata()
            .get("oracle.type-name")
            .map(String::as_str),
        Some("NUMBER")
    );
    Ok(())
}

#[rstest]
/// test conversion of Oracle NUMBER to Array Decimal128
fn test_3203(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3203",
        "id number(9), value number(9, 4)",
    )?;
    let data = [
        "90000.0000",
        "0.1000",
        "0.0200",
        "0.0030",
        "0.0004",
        "12345.6789",
        "12.5000",
        "234.5570",
        "1.0620",
    ];
    for (index, value) in data.as_slice().iter().enumerate() {
        conn.execute(
            "insert into test_3203 values (:1, to_number(:2))",
            &[&(index + 1), value],
        )?;
    }
    conn.commit()?;
    let batch = conn.query_arrow(
        "select value from test_3203 order by id",
        oracledb::BindParameters::default(),
    )?;
    let array =
        batch.column(0).as_any().downcast_ref::<Decimal128Array>().unwrap();
    let fetched_values: Vec<String> =
        (0..array.len()).map(|i| array.value_as_string(i)).collect();
    assert_eq!(fetched_values, data);
    Ok(())
}

#[rstest]
/// Tests that Arrow fetch rejects a database type without a supported Arrow
/// mapping instead of silently changing its representation.
fn test_3204(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let error = conn
        .query_arrow(
            "select xmltype('<root/>') from dual",
            oracledb::BindParameters::default(),
        )
        .expect_err("XMLTYPE must not be mapped to an arbitrary Arrow type");
    assert!(matches!(
        error.kind(),
        oracledb::ErrorKind::UnsupportedDbType(_)
            | oracledb::ErrorKind::ArrowOperation
    ));
    Ok(())
}

#[rstest]
/// test fetching LONG and LONG RAW columns as LargeUtf8 and LargeBinary
fn test_3205(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _text_guard = common::create_table_with_options(
        &conn,
        "test_3205_long",
        "id number, c long",
        "nocompress",
    )?;
    let _bytes_guard = common::create_table_with_options(
        &conn,
        "test_3205_raw",
        "id number, c long raw",
        "nocompress",
    )?;
    let text = "arrow long value".to_string();
    let bytes = b"arrow long raw value".to_vec();
    conn.execute("insert into test_3205_long values (:1, :2)", &[&1, &text])?;
    conn.execute("insert into test_3205_raw values (:1, :2)", &[&1, &bytes])?;
    let text_batch = conn.query_arrow(
        "select c from test_3205_long",
        oracledb::BindParameters::default(),
    )?;
    assert_eq!(text_batch.schema().field(0).data_type(), &DataType::LargeUtf8);
    assert_eq!(
        text_batch
            .column(0)
            .as_any()
            .downcast_ref::<LargeStringArray>()
            .unwrap()
            .value(0),
        text
    );
    let bytes_batch = conn.query_arrow(
        "select c from test_3205_raw",
        oracledb::BindParameters::default(),
    )?;
    assert_eq!(
        bytes_batch.schema().field(0).data_type(),
        &DataType::LargeBinary
    );
    assert_eq!(
        bytes_batch
            .column(0)
            .as_any()
            .downcast_ref::<LargeBinaryArray>()
            .unwrap()
            .value(0),
        bytes.as_slice()
    );
    Ok(())
}

#[rstest]
/// test default Arrow timestamp units and values for Oracle timestamp precision
fn test_3206(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let batch = conn.query_arrow(
        r#"
        select cast(timestamp '2026-01-02 03:04:05' as timestamp(0)),
               cast(timestamp '2026-01-02 03:04:05.123' as timestamp(3)),
               cast(timestamp '2026-01-02 03:04:05.123456' as timestamp(6)),
               cast(timestamp '2026-01-02 03:04:05.123456789' as timestamp(9))
        from dual
        "#,
        oracledb::BindParameters::default(),
    )?;
    let units = [
        TimeUnit::Second,
        TimeUnit::Millisecond,
        TimeUnit::Microsecond,
        TimeUnit::Nanosecond,
    ];
    for (index, unit) in units.into_iter().enumerate() {
        assert_eq!(
            batch.schema().field(index).data_type(),
            &DataType::Timestamp(unit, None)
        );
    }
    let expected = chrono::NaiveDate::from_ymd_opt(2026, 1, 2)
        .unwrap()
        .and_hms_nano_opt(3, 4, 5, 123_456_789)
        .unwrap()
        .and_utc();
    assert_eq!(
        batch
            .column(0)
            .as_any()
            .downcast_ref::<TimestampSecondArray>()
            .unwrap()
            .value(0),
        expected.timestamp()
    );
    assert_eq!(
        batch
            .column(1)
            .as_any()
            .downcast_ref::<TimestampMillisecondArray>()
            .unwrap()
            .value(0),
        expected.timestamp_millis()
    );
    assert_eq!(
        batch
            .column(2)
            .as_any()
            .downcast_ref::<TimestampMicrosecondArray>()
            .unwrap()
            .value(0),
        expected.timestamp_micros()
    );
    assert_eq!(
        batch
            .column(3)
            .as_any()
            .downcast_ref::<TimestampNanosecondArray>()
            .unwrap()
            .value(0),
        expected.timestamp_nanos_opt().unwrap()
    );
    Ok(())
}

#[rstest]
#[case::fraction(10, 4, Some("12.5"), Some("125000"))]
#[case::negative_fraction(10, 4, Some("-12.5"), Some("-125000"))]
#[case::leading_fractional_zeros(10, 4, Some("0.0001"), Some("1"))]
#[case::positive_scale_zero(10, 4, Some("0"), Some("0"))]
#[case::positive_scale_null(10, 4, None, None)]
#[case::scale_zero(
    19,
    0,
    Some("1234567890123456789"),
    Some("1234567890123456789")
)]
#[case::negative_integer(38, 0, Some("-1"), Some("-1"))]
#[case::scale_zero_zero(19, 0, Some("0"), Some("0"))]
#[case::scale_zero_null(19, 0, None, None)]
#[case::negative_scale(4, -1, Some("12340"), Some("1234"))]
#[case::negative_value_and_scale(4, -1, Some("-12340"), Some("-1234"))]
#[case::negative_scale_positive(4, -2, Some("9900"), Some("99"))]
#[case::negative_scale_negative(4, -2, Some("-9900"), Some("-99"))]
#[case::negative_scale_zero(4, -2, Some("0"), Some("0"))]
#[case::negative_scale_null(4, -2, None, None)]
#[case::negative_scale_boundary(4, -2, Some("999900"), Some("9999"))]
#[case::negative_scale_boundary_negative(4, -2, Some("-999900"), Some("-9999"))]
#[case::negative_scale_trailing_zeros(4, -2, Some("10000"), Some("100"))]
#[case::negative_scale_one_digit(4, -2, Some("100"), Some("1"))]
#[case::maximum_precision(
    38,
    0,
    Some("99999999999999999999999999999999999999"),
    Some("99999999999999999999999999999999999999")
)]
#[case::maximum_precision_negative(
    38,
    0,
    Some("-99999999999999999999999999999999999999"),
    Some("-99999999999999999999999999999999999999")
)]
#[case::maximum_positive_scale(
    38,
    38,
    Some("0.99999999999999999999999999999999999999"),
    Some("99999999999999999999999999999999999999")
)]
#[case::maximum_positive_scale_negative(
    38,
    38,
    Some("-0.99999999999999999999999999999999999999"),
    Some("-99999999999999999999999999999999999999")
)]
#[case::maximum_positive_scale_zero(38, 38, Some("0"), Some("0"))]
#[case::maximum_positive_scale_null(38, 38, None, None)]
#[case::maximum_negative_scale(
    38, -38,
    Some("100000000000000000000000000000000000000"), Some("1")
)]
#[case::maximum_negative_scale_negative(
    38, -38,
    Some("-100000000000000000000000000000000000000"), Some("-1")
)]
#[case::maximum_negative_scale_zero(38, -38, Some("0"), Some("0"))]
#[case::maximum_negative_scale_null(38, -38, None, None)]
/// test Decimal128 coefficients across scales, precision boundaries, and nulls
fn test_3208(
    conn: oracledb::Connection,
    #[case] precision: u8,
    #[case] scale: i8,
    #[case] input: Option<&str>,
    #[case] expected_coefficient: Option<&str>,
) -> Result<(), oracledb::Error> {
    // Every non-null input is exactly representable by the declared NUMBER
    // type, so the SQL CAST does not round it before the driver fetches it.
    let sql = format!(
        r#"
        select cast(to_number(:1) as number({precision}, {scale})) from dual
        "#
    );
    let batch =
        conn.query_arrow(&sql, oracledb::BindParameters::Slice(&[&[&input]]))?;
    assert_eq!(batch.num_rows(), 1);
    assert_eq!(
        batch.schema().field(0).data_type(),
        &DataType::Decimal128(precision, scale)
    );
    let values =
        batch.column(0).as_any().downcast_ref::<Decimal128Array>().unwrap();
    match expected_coefficient {
        Some(expected) => {
            assert!(!values.is_null(0));
            assert_eq!(values.value(0), expected.parse::<i128>().unwrap());
        }
        None => assert!(values.is_null(0)),
    }
    Ok(())
}

#[rstest]
/// Split and combine responses, retaining row order and the final partial
/// batch.
fn test_3209(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let sql = r#"select cast(level as number(9)) as ID
                 from dual connect by level <= 12 order by ID"#;
    let batches = conn
        .statement(sql)?
        .arrow_batch_size(5)
        .build()?
        .query_arrow_batches(oracledb::BindParameters::default())?;
    let mut sizes = Vec::new();
    let mut ids = Vec::new();
    for batch in batches {
        let batch = batch?;
        sizes.push(batch.num_rows());
        ids.extend_from_slice(
            batch
                .column(0)
                .as_any()
                .downcast_ref::<Int32Array>()
                .unwrap()
                .values(),
        );
    }
    assert_eq!(sizes, [5, 5, 2]);
    assert_eq!(ids, (1..=12).collect::<Vec<i32>>());
    Ok(())
}

#[rstest]
/// Combine bind results into two full batches and a final partial batch.
fn test_3210(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let params = arrow_array::RecordBatch::try_from_iter(vec![(
        "ID",
        std::sync::Arc::new(Int32Array::from_iter_values(1..=103))
            as arrow_array::ArrayRef,
    )])?;
    let batches = conn
        .statement("select cast(:1 as number(9)) as ID from dual")?
        .arrow_batch_size(50)
        .build()?
        .query_arrow_batches(params)?;
    let mut sizes = Vec::new();
    let mut ids = Vec::new();
    for batch in batches {
        let batch = batch?;
        sizes.push(batch.num_rows());
        ids.extend_from_slice(
            batch
                .column(0)
                .as_any()
                .downcast_ref::<Int32Array>()
                .unwrap()
                .values(),
        );
    }
    assert_eq!(sizes, [50, 50, 3]);
    assert_eq!(ids, (1..=103).collect::<Vec<i32>>());
    Ok(())
}

#[rstest]
/// An error while filling a partial batch ends iteration.
fn test_3211(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let rows: &[&[&dyn oracledb::ToDbValue]] = &[&[&1], &[&2], &[&1], &[&0]];
    let mut batches = conn
        .statement("select cast(10 / :1 as number(9)) as VALUE from dual")?
        .arrow_batch_size(2)
        .build()?
        .query_arrow_batches(rows)?;
    assert_eq!(batches.next().unwrap()?.num_rows(), 2);
    let error = batches.next().unwrap().unwrap_err();
    let arrow_schema::ArrowError::ExternalError(source) = error else {
        panic!("expected driver error");
    };
    let error = source.downcast_ref::<oracledb::Error>().unwrap();
    assert_eq!(error.db_error_code(), Some(1476));
    assert!(batches.next().is_none());
    Ok(())
}

#[rstest]
/// Without an output size, return one batch per 1,024 rows.
fn test_3212(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let sql = "select cast(level as number(9)) as ID \
              from dual connect by level <= 1025 order by ID";
    let batches =
        conn.query_arrow_batches(sql, oracledb::BindParameters::default())?;
    let mut sizes = Vec::new();
    for batch in batches {
        sizes.push(batch?.num_rows());
    }
    assert_eq!(sizes, [1024, 1]);
    Ok(())
}

#[rstest]
/// Return a short final result when fewer rows exist than the requested size.
fn test_3213(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let mut batches = conn
        .statement(
            "select cast(level as number(9)) as ID \
             from dual connect by level <= 3 order by ID",
        )?
        .arrow_batch_size(10)
        .build()?
        .query_arrow_batches(oracledb::BindParameters::default())?;
    assert_eq!(batches.next().unwrap()?.num_rows(), 3);
    assert!(batches.next().is_none());
    Ok(())
}

#[rstest]
/// Preserve the schema and yield no batches for an empty result.
fn test_3214(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let mut batches = conn
        .statement("select cast(1 as number(9)) as ID from dual where 1 = 0")?
        .arrow_batch_size(3)
        .build()?
        .query_arrow_batches(oracledb::BindParameters::default())?;
    assert_eq!(batches.schema().field(0).name(), "ID");
    assert!(batches.next().is_none());
    Ok(())
}

#[rstest]
/// test Arrow fetch for TIMESTAMP WITH TIME ZONE
fn test_3215(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let batch = conn.query_arrow(
        r#"
        select cast(to_timestamp_tz('2025-10-31 11:52:15.456 -06:00',
                   'YYYY-MM-DD HH24:MI:SS.FF3 TZH:TZM')
                   as timestamp(3) with time zone)
        from dual
        "#,
        oracledb::BindParameters::default(),
    )?;
    assert_eq!(batch.num_rows(), 1);
    assert_eq!(
        batch.schema().field(0).data_type(),
        &DataType::Timestamp(TimeUnit::Millisecond, Some("UTC".into()))
    );
    let expected_tstz = chrono::NaiveDate::from_ymd_opt(2025, 10, 31)
        .unwrap()
        .and_hms_milli_opt(17, 52, 15, 456)
        .unwrap()
        .and_utc();
    assert_eq!(
        batch
            .column(0)
            .as_any()
            .downcast_ref::<TimestampMillisecondArray>()
            .unwrap()
            .value(0),
        expected_tstz.timestamp_millis()
    );
    Ok(())
}

#[rstest]
/// test Arrow fetch for TIMESTAMP WITH LOCAL TIME ZONE
fn test_3216(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let batch = conn.query_arrow(
        r#"
        select cast(to_timestamp('2025-10-31 11:46:01.987654',
                   'YYYY-MM-DD HH24:MI:SS.FF6')
                   as timestamp(6) with local time zone)
        from dual
        "#,
        oracledb::BindParameters::default(),
    )?;
    assert_eq!(batch.num_rows(), 1);
    assert_eq!(
        batch.schema().field(0).data_type(),
        &DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into()))
    );

    let expected_ltz = chrono::NaiveDate::from_ymd_opt(2025, 10, 31)
        .unwrap()
        .and_hms_micro_opt(11, 46, 1, 987_654)
        .unwrap()
        .and_utc();
    assert_eq!(
        batch
            .column(0)
            .as_any()
            .downcast_ref::<TimestampMicrosecondArray>()
            .unwrap()
            .value(0),
        expected_ltz.timestamp_micros()
    );
    Ok(())
}

#[rstest]
/// Fetch Oracle INTERVAL YEAR TO MONTH as Arrow MonthDayNano by default.
#[case::positive("interval '25-10' year(2) to month", Some(310))]
#[case::negative("interval '-2-3' year(2) to month", Some(-27))]
#[case::null("cast(null as interval year(2) to month)", None)]
fn test_3217(
    conn: oracledb::Connection,
    #[case] expr: &str,
    #[case] expected_value: Option<i32>,
) -> Result<(), oracledb::Error> {
    let sql = format!("select {expr} from dual");
    let batch = conn.query_arrow(&sql, oracledb::BindParameters::default())?;
    assert_eq!(batch.num_rows(), 1);
    assert_eq!(
        batch.schema().field(0).data_type(),
        &DataType::Interval(IntervalUnit::MonthDayNano)
    );
    let values = batch
        .column(0)
        .as_any()
        .downcast_ref::<IntervalMonthDayNanoArray>()
        .unwrap();
    if let Some(expected_months) = expected_value {
        assert_eq!(values.value(0).months, expected_months);
        assert_eq!(values.value(0).days, 0);
        assert_eq!(values.value(0).nanoseconds, 0);
    } else {
        assert!(values.is_null(0));
    }
    Ok(())
}

#[rstest]
/// Fetch Oracle INTERVAL DAY TO SECOND as Arrow MonthDayNano by default.
#[case::positive(
    "interval '5 03:04:06.123456789' day(2) to second(9)",
    Some((5, 11_046_123_456_789))
)]
#[case::positive(
    "interval '-1 02:03:04.987654321' day(2) to second(9)",
    Some((-1, -7_384_987_654_321))
)]
#[case::null("cast(null as interval day(2) to second(9))", None)]
fn test_3218(
    conn: oracledb::Connection,
    #[case] expr: &str,
    #[case] expected_value: Option<(i32, i64)>,
) -> Result<(), oracledb::Error> {
    let sql = format!("select {expr} from dual");
    let batch = conn.query_arrow(&sql, oracledb::BindParameters::default())?;
    assert_eq!(
        batch.schema().field(0).data_type(),
        &DataType::Interval(IntervalUnit::MonthDayNano)
    );
    let values = batch
        .column(0)
        .as_any()
        .downcast_ref::<IntervalMonthDayNanoArray>()
        .unwrap();
    if let Some((expected_days, expected_nanoseconds)) = expected_value {
        assert_eq!(values.value(0).months, 0);
        assert_eq!(values.value(0).days, expected_days);
        assert_eq!(values.value(0).nanoseconds, expected_nanoseconds);
    } else {
        assert!(values.is_null(0));
    }
    Ok(())
}

#[rstest]
/// Return an error when a year-month interval exceeds Arrow's i32 month range.
fn test_3219(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let error = conn
        .query_arrow(
            "select interval '999999999-11' year(9) to month from dual",
            oracledb::BindParameters::default(),
        )
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "INTERVAL YEAR TO MONTH exceeds Arrow month range"
    );
    Ok(())
}

#[rstest]
/// Test a duplicated row when it starts a new Arrow batch.
fn test_3220(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let sql = r#"
        select cast(case level when 1 then 1 when 4 then 3 else 2 end
                    as number(9)) as ID,
               cast(case level when 1 then 'first' when 4 then 'last'
                         else 'same' end as varchar2(30)) as VALUE
        from dual
        connect by level <= 4
        order by level
        "#;
    // Split one database fetch into two Arrow batches.
    let mut batches = conn
        .statement(sql)?
        .prefetch_rows(0)
        .fetch_array_size(4)
        .arrow_batch_size(2)
        .build()?
        .query_arrow_batches(oracledb::BindParameters::default())?;
    for (expected_ids, expected_values) in [
        (vec![1, 2], vec!["first", "same"]),
        (vec![2, 3], vec!["same", "last"]),
    ] {
        let batch = batches.next().unwrap()?;
        let ids =
            batch.column(0).as_any().downcast_ref::<Int32Array>().unwrap();
        let values =
            batch.column(1).as_any().downcast_ref::<StringArray>().unwrap();
        assert_eq!(ids, &Int32Array::from(expected_ids));
        assert_eq!(values, &StringArray::from(expected_values));
    }
    assert!(batches.next().is_none());
    Ok(())
}
