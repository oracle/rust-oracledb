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
// test_3100_arrow_bind()
//-----------------------------------------------------------------------------

#![cfg(feature = "arrow")]

mod common;

use std::sync::Arc;

use arrow_array::Array;
use arrow_array::BinaryArray;
use arrow_array::BooleanArray;
use arrow_array::Date32Array;
use arrow_array::Decimal128Array;
use arrow_array::Decimal256Array;
use arrow_array::FixedSizeBinaryArray;
use arrow_array::Float16Array;
use arrow_array::Float32Array;
use arrow_array::Float64Array;
use arrow_array::Int8Array;
use arrow_array::Int16Array;
use arrow_array::Int32Array;
use arrow_array::Int64Array;
use arrow_array::NullArray;
use arrow_array::RecordBatch;
use arrow_array::StringArray;
use arrow_array::TimestampMicrosecondArray;
use arrow_array::TimestampMillisecondArray;
use arrow_array::TimestampNanosecondArray;
use arrow_array::TimestampSecondArray;
use arrow_array::UInt8Array;
use arrow_array::UInt16Array;
use arrow_array::UInt32Array;
use arrow_array::UInt64Array;
use arrow_array::types::ArrowPrimitiveType;
use arrow_array::types::Decimal256Type;
use arrow_array::types::Float16Type;
use arrow_schema::DataType;
use arrow_schema::Field;
use arrow_schema::Schema;
use arrow_schema::TimeUnit;
use rstest::*;

use common::conn;

#[rstest]
/// test binding Arrow arrays without materializing row values
fn test_3100(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3100",
        "id number(10), amount number(10, 2), note varchar2(30)",
    )?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("ID", DataType::Int32, false),
        Field::new("AMOUNT", DataType::Float64, false),
        Field::new("NOTE", DataType::Utf8, true),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int32Array::from(vec![1, 2, 3])),
            Arc::new(Float64Array::from(vec![12.5, 13.75, 14.0])),
            Arc::new(StringArray::from(vec![
                Some("first"),
                None,
                Some("third"),
            ])),
        ],
    )
    .unwrap();

    let result = conn
        .execute_batch("insert into test_3100 values (:1, :2, :3)", batch)?;
    assert_eq!(result.rows_affected(), 3);

    let cursor = conn.query(
        r#"
        select id, cast(amount as binary_double), note
        from test_3100 order by id
        "#,
        &[],
    )?;
    let mut rows = Vec::new();
    for row in cursor {
        let row = row?;
        rows.push((
            row.get::<i32>(0)?,
            row.get::<f64>(1)?,
            row.get::<Option<String>>(2)?,
        ));
    }
    assert_eq!(
        rows,
        vec![
            (1, 12.5, Some("first".to_string())),
            (2, 13.75, None),
            (3, 14.0, Some("third".to_string())),
        ]
    );
    Ok(())
}

#[rstest]
/// test binding Arrow text and binary arrays as Oracle LOB datatypes
fn test_3101(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3101",
        "id number(10), c_text clob, c_bytes blob",
    )?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("ID", DataType::Int32, false),
        Field::new("C_TEXT", DataType::Utf8, true),
        Field::new("C_BYTES", DataType::Binary, true),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int32Array::from(vec![1])),
            Arc::new(StringArray::from(vec![Some("arrow clob value")])),
            Arc::new(BinaryArray::from_vec(vec![
                b"arrow blob value".as_slice(),
            ])),
        ],
    )
    .unwrap();
    let result = conn
        .execute_batch("insert into test_3101 values (:1, :2, :3)", batch)?;
    assert_eq!(result.rows_affected(), 1);

    let row = conn.query_row("select c_text, c_bytes from test_3101", &[])?;
    assert_eq!(row.get::<String>(0)?, "arrow clob value");
    assert_eq!(row.get::<Vec<u8>>(1)?, b"arrow blob value");
    Ok(())
}

#[rstest]
/// test querying with Arrow bind rows
fn test_3102(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let schema = Arc::new(Schema::new(vec![Field::new(
        "VALUE",
        DataType::Int32,
        false,
    )]));
    let batch = RecordBatch::try_new(
        schema,
        vec![Arc::new(Int32Array::from(vec![11, 22, 33]))],
    )
    .unwrap();
    let batch_result =
        conn.query_arrow("select cast(:1 as number(9, 0)) from dual", batch)?;
    let values = batch_result
        .column(0)
        .as_any()
        .downcast_ref::<Int32Array>()
        .unwrap()
        .values()
        .to_vec();

    assert_eq!(values, vec![11, 22, 33]);
    Ok(())
}

#[rstest]
/// test binding Arrow primitive numeric arrays to Oracle NUMBER columns
fn test_3103(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3103",
        r#"
        c_int8 number(3),
        c_int16 number(5),
        c_int32 number(10),
        c_int64 number(19),
        c_uint8 number(3),
        c_uint16 number(5),
        c_uint32 number(10),
        c_uint64 number(20),
        c_decimal number(10, 2)
        "#,
    )?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("C_INT8", DataType::Int8, false),
        Field::new("C_INT16", DataType::Int16, false),
        Field::new("C_INT32", DataType::Int32, false),
        Field::new("C_INT64", DataType::Int64, false),
        Field::new("C_UINT8", DataType::UInt8, false),
        Field::new("C_UINT16", DataType::UInt16, false),
        Field::new("C_UINT32", DataType::UInt32, false),
        Field::new("C_UINT64", DataType::UInt64, false),
        Field::new("C_DECIMAL", DataType::Decimal128(10, 2), false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int8Array::from(vec![-8i8])),
            Arc::new(Int16Array::from(vec![-1600i16])),
            Arc::new(Int32Array::from(vec![-320_000i32])),
            Arc::new(Int64Array::from(vec![-6_400_000_000i64])),
            Arc::new(UInt8Array::from(vec![8u8])),
            Arc::new(UInt16Array::from(vec![1600u16])),
            Arc::new(UInt32Array::from(vec![320_000u32])),
            Arc::new(UInt64Array::from(vec![6_400_000_000u64])),
            Arc::new(
                Decimal128Array::from(vec![12345i128])
                    .with_data_type(DataType::Decimal128(10, 2)),
            ),
        ],
    )
    .unwrap();

    let result = conn.execute_batch(
        "insert into test_3103 values (:1, :2, :3, :4, :5, :6, :7, :8, :9)",
        batch,
    )?;
    assert_eq!(result.rows_affected(), 1);

    let cursor = conn.query(
        r#"
        select
            c_int8,
            c_int16,
            c_int32,
            c_int64,
            c_uint8,
            c_uint16,
            c_uint32,
            c_uint64,
            cast(c_decimal as binary_double)
        from test_3103
        "#,
        &[],
    )?;
    for row in cursor {
        let row = row?;
        assert_eq!(row.get::<i8>(0)?, -8);
        assert_eq!(row.get::<i16>(1)?, -1600);
        assert_eq!(row.get::<i32>(2)?, -320_000);
        assert_eq!(row.get::<i64>(3)?, -6_400_000_000);
        assert_eq!(row.get::<u8>(4)?, 8);
        assert_eq!(row.get::<u16>(5)?, 1600);
        assert_eq!(row.get::<u32>(6)?, 320_000);
        assert_eq!(row.get::<u64>(7)?, 6_400_000_000);
        assert_eq!(row.get::<f64>(8)?, 123.45);
    }
    Ok(())
}

#[rstest]
/// test binding Arrow scalar, text, binary, and timestamp arrays
fn test_3104(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    if common::skip_unless_native_boolean_supported(&conn) {
        return Ok(());
    }
    let _guard = common::create_table(
        &conn,
        "test_3104",
        r#"
        c_bool boolean,
        c_float binary_float,
        c_double binary_double,
        c_text varchar2(30),
        c_raw raw(10),
        c_ts timestamp(6),
        c_date date
        "#,
    )?;
    let schema = Arc::new(Schema::new(vec![
        Field::new("C_BOOL", DataType::Boolean, false),
        Field::new("C_FLOAT", DataType::Float32, false),
        Field::new("C_DOUBLE", DataType::Float64, false),
        Field::new("C_TEXT", DataType::Utf8, true),
        Field::new("C_RAW", DataType::Binary, true),
        Field::new(
            "C_TS",
            DataType::Timestamp(TimeUnit::Microsecond, None),
            false,
        ),
        Field::new("C_DATE", DataType::Date32, false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(BooleanArray::from(vec![true])),
            Arc::new(Float32Array::from(vec![1.25f32])),
            Arc::new(Float64Array::from(vec![2.5f64])),
            Arc::new(StringArray::from(vec![Some("arrow")])),
            Arc::new(BinaryArray::from_vec(vec![b"raw".as_slice()])),
            Arc::new(TimestampMicrosecondArray::from(vec![
                1_735_689_600_123_456i64,
            ])),
            Arc::new(Date32Array::from(vec![20_089i32])),
        ],
    )
    .unwrap();
    let result = conn.execute_batch(
        "insert into test_3104 values (:1, :2, :3, :4, :5, :6, :7)",
        batch,
    )?;
    assert_eq!(result.rows_affected(), 1);

    let batch = conn.query_arrow(
        r#"
        select
            c_bool,
            c_float,
            c_double,
            c_text,
            c_raw,
            c_ts,
            c_date
        from test_3104
        "#,
        oracledb::BindParameters::default(),
    )?;

    assert_eq!(batch.num_rows(), 1);
    assert!(
        batch
            .column(0)
            .as_any()
            .downcast_ref::<BooleanArray>()
            .unwrap()
            .value(0)
    );
    assert_eq!(
        batch
            .column(1)
            .as_any()
            .downcast_ref::<Float32Array>()
            .unwrap()
            .value(0),
        1.25
    );
    assert_eq!(
        batch
            .column(2)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap()
            .value(0),
        2.5
    );
    assert_eq!(
        batch
            .column(3)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap()
            .value(0),
        "arrow"
    );
    assert_eq!(
        batch
            .column(4)
            .as_any()
            .downcast_ref::<BinaryArray>()
            .unwrap()
            .value(0),
        b"raw"
    );
    assert_eq!(
        batch
            .column(5)
            .as_any()
            .downcast_ref::<TimestampMicrosecondArray>()
            .unwrap()
            .value(0),
        1_735_689_600_123_456
    );
    assert_eq!(
        batch
            .column(6)
            .as_any()
            .downcast_ref::<TimestampSecondArray>()
            .unwrap()
            .value(0),
        1_735_689_600
    );
    Ok(())
}

#[rstest]
/// test using execute_batch for non-keyed UPDATE statements
fn test_3105(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    // Avoid ORA-12860: deadlock detected while waiting for a sibling row lock.
    conn.execute("alter session disable parallel dml", &[])?;
    conn.execute("alter session disable parallel query", &[])?;

    let _guard = common::create_table(
        &conn,
        "test_3105",
        "id number(9), value number(9)",
    )?;
    conn.execute("insert into test_3105 values (1, 10)", &[])?;
    conn.execute("insert into test_3105 values (2, 20)", &[])?;
    conn.execute("insert into test_3105 values (3, 30)", &[])?;

    let update_sql = "update test_3105 set value = :1 where id = :2";
    let schema = Arc::new(Schema::new(vec![
        Field::new("VALUE", DataType::Int32, false),
        Field::new("ID", DataType::Int32, false),
    ]));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(Int32Array::from(vec![100, 300])),
            Arc::new(Int32Array::from(vec![1, 3])),
        ],
    )
    .unwrap();

    let result = conn.execute_batch(update_sql, batch).unwrap_or_else(|err| {
        panic!("Arrow execute_batch() update failed: {err}")
    });

    assert_eq!(result.rows_affected(), 2);
    let cursor =
        conn.query("select id, value from test_3105 order by id", &[])?;
    let mut rows = Vec::new();
    for row in cursor {
        let row = row?;
        rows.push((row.get::<i32>(0)?, row.get::<i32>(1)?));
    }
    assert_eq!(rows, vec![(1, 100), (2, 20), (3, 300)]);
    Ok(())
}

#[rstest]
/// test using execute_batch() for keyed DELETE statements
fn test_3106(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3106",
        "id number(9) primary key, value number(9)",
    )?;
    conn.execute("insert into test_3106 values (1, 10)", &[])?;
    conn.execute("insert into test_3106 values (2, 20)", &[])?;
    conn.execute("insert into test_3106 values (3, 30)", &[])?;

    let schema =
        Arc::new(Schema::new(vec![Field::new("ID", DataType::Int32, false)]));
    let batch = RecordBatch::try_new(
        schema,
        vec![Arc::new(Int32Array::from(vec![1, 3]))],
    )
    .unwrap();

    let result =
        conn.execute_batch("delete from test_3106 where id = :1", batch)?;

    assert_eq!(result.rows_affected(), 2);
    assert_eq!(
        conn.query_row("select id from test_3106", &[],)?.get::<i32>(0)?,
        2
    );
    Ok(())
}

#[rstest]
/// test binding Arrow timestamps to TIMESTAMP WITH TIME ZONE columns
fn test_3109(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3109",
        "id number, c timestamp(6) with time zone",
    )?;

    // Arrow timestamp values are microseconds since 1970-01-01 00:00:00 UTC.
    // These represent 2025-01-01 00:00:00.123456 UTC, the same date/time
    // without fractional seconds, and a null value.
    // The timezone metadata selects the TIMESTAMP WITH TIME ZONE bind path;
    // it does not change the instants represented by the numeric values.
    // Asia/Kolkata displays the first value as 2025-01-01 05:30:00.123456
    // +05:30, the same instant as 2025-01-01 00:00:00.123456 UTC. The driver
    // stores the UTC representation with offset +00:00, without retaining
    // the Asia/Kolkata timezone name.
    let timestamps = TimestampMicrosecondArray::from(vec![
        Some(1_735_689_600_123_456),
        Some(1_735_689_600_000_000),
        None,
    ])
    .with_timezone("Asia/Kolkata");
    let batch = RecordBatch::try_new(
        Arc::new(Schema::new(vec![
            Field::new("ID", DataType::Int32, false),
            Field::new("C", timestamps.data_type().clone(), true),
        ])),
        vec![Arc::new(Int32Array::from(vec![1, 2, 3])), Arc::new(timestamps)],
    )
    .unwrap();
    assert_eq!(
        conn.execute_batch("insert into test_3109 values (:1, :2)", batch)?
            .rows_affected(),
        3
    );

    // Check the stored date/time, fractional seconds, and UTC offset directly.
    let cursor = conn.query(
        r#"
        select to_char(c, 'YYYY-MM-DD HH24:MI:SS.FF6 TZH:TZM')
        from test_3109 order by id
        "#,
        &[],
    )?;
    let mut values = Vec::new();
    for row in cursor {
        values.push(row?.get::<Option<String>>(0)?);
    }
    assert_eq!(
        values,
        vec![
            Some("2025-01-01 00:00:00.123456 +00:00".to_string()),
            Some("2025-01-01 00:00:00.000000 +00:00".to_string()),
            None,
        ]
    );
    Ok(())
}

#[rstest]
/// test binding Float16, FixedSizeBinary, and Null arrays
fn test_3110(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    let _guard = common::create_table(
        &conn,
        "test_3110",
        "id number, c_float binary_float, c_raw raw(4), c_null number",
    )?;
    let first_bytes = [0x00, 0xFF, 0x80, 0x01];
    let last_bytes = [0x01, 0x00, 0x00, 0xFF];
    let bytes = FixedSizeBinaryArray::try_from_sparse_iter_with_size(
        [Some(first_bytes.as_slice()), None, Some(last_bytes.as_slice())]
            .into_iter(),
        4,
    )
    .unwrap();
    let floats = Float16Array::from(vec![
        Some(<Float16Type as ArrowPrimitiveType>::Native::from_f32(1.5)),
        None,
        Some(<Float16Type as ArrowPrimitiveType>::Native::from_f32(-2.25)),
    ]);
    let batch = RecordBatch::try_new(
        Arc::new(Schema::new(vec![
            Field::new("ID", DataType::Int32, false),
            Field::new("C_FLOAT", DataType::Float16, true),
            Field::new("C_RAW", DataType::FixedSizeBinary(4), true),
            Field::new("C_NULL", DataType::Null, true),
        ])),
        vec![
            Arc::new(Int32Array::from(vec![1, 2, 3])),
            Arc::new(floats),
            Arc::new(bytes),
            Arc::new(NullArray::new(3)),
        ],
    )
    .unwrap();
    assert_eq!(
        conn.execute_batch(
            "insert into test_3110 values (:1, :2, :3, :4)",
            batch,
        )?
        .rows_affected(),
        3
    );
    let mut values = Vec::new();
    for row in conn.query(
        "select c_float, c_raw, c_null from test_3110 order by id",
        &[],
    )? {
        let row = row?;
        values.push((
            row.get::<Option<f32>>(0)?,
            row.get::<Option<Vec<u8>>>(1)?,
            row.get::<Option<i32>>(2)?,
        ));
    }
    assert_eq!(
        values,
        vec![
            (Some(1.5), Some(first_bytes.to_vec()), None),
            (None, None, None),
            (Some(-2.25), Some(last_bytes.to_vec()), None),
        ]
    );
    Ok(())
}

#[rstest]
#[case::seconds_max(TimeUnit::Second, i64::MAX)]
#[case::seconds_min(TimeUnit::Second, i64::MIN)]
#[case::milliseconds_max(TimeUnit::Millisecond, i64::MAX)]
#[case::milliseconds_min(TimeUnit::Millisecond, i64::MIN)]
#[case::microseconds_max(TimeUnit::Microsecond, i64::MAX)]
#[case::microseconds_min(TimeUnit::Microsecond, i64::MIN)]
/// test out-of-range Arrow timestamp binds return an error
fn test_3111(
    conn: oracledb::Connection,
    #[case] unit: TimeUnit,
    #[case] value: i64,
) -> Result<(), oracledb::Error> {
    let values = vec![Some(value)];
    let array: Arc<dyn Array> = match unit {
        TimeUnit::Second => Arc::new(TimestampSecondArray::from(values)),
        TimeUnit::Millisecond => {
            Arc::new(TimestampMillisecondArray::from(values))
        }
        TimeUnit::Microsecond => {
            Arc::new(TimestampMicrosecondArray::from(values))
        }
        TimeUnit::Nanosecond => {
            Arc::new(TimestampNanosecondArray::from(values))
        }
    };
    let batch = RecordBatch::try_from_iter([("VALUE", array)]).unwrap();
    let error = conn
        .query_arrow("select :1 from dual", batch)
        .expect_err("out-of-range timestamps must be rejected");
    assert!(matches!(error.kind(), oracledb::ErrorKind::OutOfRange(_)));
    Ok(())
}

#[rstest]
#[case::positive_scale("12345", 5, 2, "123.45".into())]
#[case::integer(
    "12345678901234567890123456789012345678", 38, 0,
    "12345678901234567890123456789012345678".into()
)]
#[case::coefficient_beyond_i128(
    "1000000000000000000000000000000000000000", 40, 2,
    format!("1{}", "0".repeat(37))
)]
#[case::precision_76(
    concat!("10000000000000000000000000000000000000", "00000000000000000000000000000000000000"),
    76, 38, format!("1{}", "0".repeat(37))
)]
#[case::negative_scale("99", 2, -2, "9900".into())]
#[case::small_fraction("1", 76, 76, format!("0.{}1", "0".repeat(75)))]
#[case::maximum_exponent("1", 1, -125, format!("1{}", "0".repeat(125)))]
/// test binding Decimal256 values preserves positive, negative, zero, and null values
fn test_3112(
    conn: oracledb::Connection,
    #[case] coefficient: &str,
    #[case] precision: u8,
    #[case] scale: i8,
    #[case] expected: String,
) -> Result<(), oracledb::Error> {
    type Decimal256Value = <Decimal256Type as ArrowPrimitiveType>::Native;
    let value = coefficient.parse::<Decimal256Value>().unwrap();
    let values = Decimal256Array::from(vec![
        Some(value),
        Some(-value),
        Some(Decimal256Value::default()),
        None,
    ])
    .with_precision_and_scale(precision, scale)?;
    let input = RecordBatch::try_from_iter([(
        "VALUE",
        Arc::new(values) as Arc<dyn Array>,
    )])?;
    let schema =
        Arc::new(Schema::new(vec![Field::new("VALUE", DataType::Utf8, true)]));
    let batch = conn
        .statement("select :1 from dual")?
        .with_requested_schema(schema)
        .build()?
        .query_arrow(input)?;
    assert_eq!(batch.num_rows(), 4);
    let result =
        batch.column(0).as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(result.value(0), expected);
    assert_eq!(result.value(1), format!("-{expected}"));
    assert_eq!(result.value(2), "0");
    assert!(result.is_null(3));
    Ok(())
}

#[rstest]
#[case::too_many_digits("11111111111111111111111111111111111111111", 41, 0)]
#[case::alignment_overflow("1111111111111111111111111111111111111111", 40, 1)]
#[case::exponent_overflow("1", 1, -126)]
#[case::negative_exponent_overflow("-1", 1, -126)]
/// test Decimal256 values that exceed Oracle NUMBER storage return errors
fn test_3113(
    conn: oracledb::Connection,
    #[case] coefficient: &str,
    #[case] precision: u8,
    #[case] scale: i8,
) -> Result<(), oracledb::Error> {
    type Decimal256Value = <Decimal256Type as ArrowPrimitiveType>::Native;
    let value = coefficient.parse::<Decimal256Value>().unwrap();
    let values = Decimal256Array::from(vec![
        Some(Decimal256Value::default()),
        None,
        Some(value),
    ])
    .with_precision_and_scale(precision, scale)?;
    let expected = values.value_as_string(2);
    let input = RecordBatch::try_from_iter([(
        "VALUE",
        Arc::new(values) as Arc<dyn Array>,
    )])?;
    let error = conn.query_arrow("select :1 from dual", input).unwrap_err();
    assert_eq!(
        error.kind(),
        &oracledb::ErrorKind::InvalidOracleNumber(expected)
    );
    Ok(())
}

#[rstest]
/// test a Decimal256 coefficient must fit its declared Arrow precision when
/// binding
fn test_3114(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    type Decimal256Value = <Decimal256Type as ArrowPrimitiveType>::Native;
    let values = Decimal256Array::from(vec![Decimal256Value::from_i128(123)])
        .with_precision_and_scale(2, 0)?;
    let input = RecordBatch::try_from_iter([(
        "VALUE",
        Arc::new(values) as Arc<dyn Array>,
    )])?;
    let error = conn.query_arrow("select :1 from dual", input).unwrap_err();
    assert_eq!(error.kind(), &oracledb::ErrorKind::ArrowOperation);
    Ok(())
}

#[rstest]
/// test Decimal256 batch insert and fetch
fn test_3115(conn: oracledb::Connection) -> Result<(), oracledb::Error> {
    type Decimal256Value = <Decimal256Type as ArrowPrimitiveType>::Native;
    let _guard = common::create_table(
        &conn,
        "test_3115",
        "id number(9) primary key, value number",
    )?;
    let expected_text = [
        "9007199254740993",
        "22222222222222222222222222222222222222",
        "88888888888888888888.888888888888888888",
        "-0.0000000000000000000000000000000000001",
        "0.99999999999999999999999999999999999999",
        "1.9876543210987654321098765432109876543",
        "9876543210987654321098765432109876543.7",
    ];
    let coefficients = [
        format!("9007199254740993{}", "0".repeat(38)),
        format!("22222222222222222222222222222222222222{}", "0".repeat(38)),
        format!("88888888888888888888888888888888888888{}", "0".repeat(20)),
        "-10".into(),
        "99999999999999999999999999999999999999".into(),
        "198765432109876543210987654321098765430".into(),
        format!("98765432109876543210987654321098765437{}", "0".repeat(37)),
    ];
    let values = Decimal256Array::from(
        coefficients
            .iter()
            .map(|v| v.parse::<Decimal256Value>().unwrap())
            .collect::<Vec<_>>(),
    )
    .with_precision_and_scale(76, 38)?;
    let ids =
        Int32Array::from((1..=expected_text.len() as i32).collect::<Vec<_>>());
    let input = RecordBatch::try_from_iter([
        ("ID", Arc::new(ids) as Arc<dyn Array>),
        ("VALUE", Arc::new(values) as Arc<dyn Array>),
    ])?;
    let result =
        conn.execute_batch("insert into test_3115 values (:1, :2)", input)?;
    assert_eq!(result.rows_affected(), expected_text.len() as u64);
    let schema = Arc::new(Schema::new(vec![Field::new(
        "VALUE",
        DataType::Decimal256(76, 38),
        true,
    )]));
    let batch = conn
        .statement("select value from test_3115 order by id")?
        .with_requested_schema(schema.clone())
        .build()?
        .query_arrow(oracledb::BindParameters::default())?;
    assert_eq!(batch.schema(), schema);
    assert_eq!(batch.num_rows(), expected_text.len());
    let values =
        batch.column(0).as_any().downcast_ref::<Decimal256Array>().unwrap();
    for (index, expected) in coefficients.iter().enumerate() {
        assert!(!values.is_null(index));
        assert_eq!(values.value(index).to_string(), *expected);
    }
    let schema =
        Arc::new(Schema::new(vec![Field::new("VALUE", DataType::Utf8, true)]));
    let batch = conn
        .statement("select value from test_3115 order by id")?
        .with_requested_schema(schema)
        .build()?
        .query_arrow(oracledb::BindParameters::default())?;
    assert_eq!(batch.num_rows(), expected_text.len());
    let values =
        batch.column(0).as_any().downcast_ref::<StringArray>().unwrap();
    for (index, expected) in expected_text.iter().enumerate() {
        assert!(!values.is_null(index));
        assert_eq!(values.value(index), *expected);
    }
    Ok(())
}

#[rstest]
#[case(TimeUnit::Second)]
#[case(TimeUnit::Millisecond)]
#[case(TimeUnit::Microsecond)]
#[case(TimeUnit::Nanosecond)]
/// test Arrow timestamp round trips before the Unix epoch
fn test_3116(
    conn: oracledb::Connection,
    #[case] unit: TimeUnit,
) -> Result<(), oracledb::Error> {
    let values = vec![Some(-1)];
    let array: Arc<dyn Array> = match unit {
        TimeUnit::Second => Arc::new(TimestampSecondArray::from(values)),
        TimeUnit::Millisecond => {
            Arc::new(TimestampMillisecondArray::from(values))
        }
        TimeUnit::Microsecond => {
            Arc::new(TimestampMicrosecondArray::from(values))
        }
        TimeUnit::Nanosecond => {
            Arc::new(TimestampNanosecondArray::from(values))
        }
    };
    let batch =
        RecordBatch::try_from_iter([("VALUE", array.clone())]).unwrap();
    let fetched = conn
        .statement("select :1 from dual")?
        .with_requested_schema(batch.schema())
        .build()?
        .query_arrow(batch)?;
    assert_eq!(fetched.column(0).to_data(), array.to_data());
    Ok(())
}
