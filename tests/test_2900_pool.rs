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
// test_2900_pool()
//-----------------------------------------------------------------------------

use rstest::*;
use std::time::Duration;
use std::time::Instant;

mod common;

fn pool_config(
    min_connections: usize,
    max_connections: usize,
    connection_increment: usize,
) -> Result<oracledb::PoolConfig, oracledb::Error> {
    let test_config = oracledb::get_test_config();
    Ok(oracledb::PoolConfig::default()
        .set_credentials(&test_config.user, &test_config.password)
        .set_connect_string(&test_config.connect_string)?
        .set_min_connections(min_connections)
        .set_max_connections(max_connections)
        .set_connection_increment(connection_increment))
}

#[test]
/// Tests pool acquire/release, accounting and close behavior.
fn test_2900() -> Result<(), oracledb::Error> {
    let mut pool = oracledb::create_pool(pool_config(0, 2, 1)?)?;
    assert_eq!(pool.busy_count()?, 0);

    let mut connection = pool.acquire()?;
    assert_eq!(pool.busy_count()?, 1);
    assert!(pool.open_count()? >= 1);
    connection.ping()?;
    connection.close()?;
    assert_eq!(pool.busy_count()?, 0);

    let connection = pool.acquire()?;
    assert_eq!(pool.busy_count()?, 1);
    drop(connection);
    assert_eq!(pool.busy_count()?, 0);

    pool.close()?;
    assert!(pool.acquire().is_err());
    assert!(pool.open_count().is_err());
    assert!(pool.busy_count().is_err());
    assert!(pool.close().is_err());
    Ok(())
}

#[test]
/// Tests pool size validation before the manager thread is created.
fn test_2901() -> Result<(), oracledb::Error> {
    assert!(oracledb::create_pool(pool_config(2, 1, 1)?).is_err());
    assert!(oracledb::create_pool(pool_config(1, 2, 0)?).is_err());
    Ok(())
}

#[test]
/// Tests that a close request with a checked-out connection is rejected and
/// the pool remains usable after the rejection.
fn test_2902() -> Result<(), oracledb::Error> {
    let mut pool = oracledb::create_pool(pool_config(0, 1, 1)?)?;
    let mut connection = pool.acquire()?;

    let err = pool
        .close()
        .expect_err("closing a pool with a checked-out connection must fail");
    assert!(matches!(err.kind(), oracledb::ErrorKind::PoolHasBusyConnections));
    connection.ping()?;

    connection.close()?;
    assert_eq!(pool.busy_count()?, 0);
    pool.close()?;
    Ok(())
}

#[test]
/// Tests dynamic growth is bounded by max_connections for busy connections.
fn test_2903() -> Result<(), oracledb::Error> {
    let pool = oracledb::create_pool(pool_config(0, 2, 1)?)?;
    let mut first = pool.acquire()?;
    let mut second = pool.acquire()?;

    assert_eq!(pool.busy_count()?, 2);
    assert_eq!(pool.open_count()?, 2);
    first.ping()?;
    second.ping()?;

    first.close()?;
    second.close()?;
    assert_eq!(pool.busy_count()?, 0);
    assert_eq!(pool.open_count()?, 2);
    Ok(())
}

#[test]
/// Verifies releasing a pooled connection rolls back uncommitted work before
/// the physical session can be acquired again.
fn test_2904() -> Result<(), oracledb::Error> {
    let observer = common::conn();
    let _guard = common::create_table(&observer, "test_2904", "id number")?;
    let mut pool = oracledb::create_pool(pool_config(0, 1, 1)?)?;

    let mut first = pool.acquire()?;
    let first_session_id = first.session_id()?;
    first.execute("insert into test_2904 values (1)", &[])?;
    first.close()?;

    let mut second = pool.acquire()?;
    assert_eq!(second.session_id()?, first_session_id);
    let row = second.query_row("select count(*) from test_2904", &[])?;
    let count: i32 = row.get(0)?;
    second.close()?;
    pool.close()?;

    assert_eq!(count, 0, "pooled release leaked an open transaction");
    Ok(())
}

#[test]
/// Verifies the call timeout used for the internal pool ping is cleared before
/// the connection is returned to the caller and that any value set on an
/// acquired connection is cleared before returned to a subsequent caller.
fn test_2905() -> Result<(), oracledb::Error> {
    let config = pool_config(0, 1, 1)?
        .set_ping_interval(Some(Duration::ZERO))
        .set_ping_timeout(Duration::from_secs(2));
    let mut pool = oracledb::create_pool(config)?;
    let mut first = pool.acquire()?;
    let first_session_id = first.session_id()?;
    first.set_call_timeout(Some(Duration::from_millis(375)))?;
    first.close()?;

    let mut second = pool.acquire()?;
    assert_eq!(second.session_id()?, first_session_id);
    let call_timeout = second.call_timeout()?;
    second.close()?;
    pool.close()?;

    assert_eq!(call_timeout, None);
    Ok(())
}

#[test]
/// Verifies that when creating a connection fails, that the busy count is not
/// incremented.
fn test_2906() -> Result<(), oracledb::Error> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    drop(listener);
    let config = oracledb::PoolConfig::default()
        .set_credentials("unused", "unused")
        .set_connect_string(&format!("{address}/unused"))?
        .set_min_connections(0)
        .set_max_connections(1);
    let mut pool = oracledb::create_pool(config)?;
    let _error = pool.acquire().unwrap_err();
    assert_eq!(pool.busy_count()?, 0);
    assert_eq!(pool.open_count()?, 0);
    pool.close()?;
    Ok(())
}

#[test]
/// Verifies that the number of open connections in the pool increases by the
/// pool increment, but only when needed.
fn test_2907() -> Result<(), oracledb::Error> {
    let mut pool = oracledb::create_pool(pool_config(1, 5, 1)?)?;
    std::thread::sleep(Duration::from_millis(1000));
    assert_eq!(pool.open_count()?, 1);
    pool.close()?;
    Ok(())
}

#[rstest]
/// Tests that startup and on-demand growth complete the configured batch.
#[case::startup(3, 16, 1, 3)]
#[case::on_demand(0, 16, 4, 4)]
#[case::fixed_size(2, 2, 0, 2)]
fn test_2908(
    #[case] min_connections: usize,
    #[case] max_connections: usize,
    #[case] connection_increment: usize,
    #[case] expected_open_count: usize,
) -> Result<(), oracledb::Error> {
    let config =
        pool_config(min_connections, max_connections, connection_increment)?;
    let mut pool = oracledb::create_pool(config)?;
    let connection = pool.acquire()?;

    // Bound the wait so stalled growth fails instead of hanging the test.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let open_count = pool.open_count()?;
        if open_count == expected_open_count || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(pool.open_count()?, expected_open_count);

    drop(connection);
    pool.close()?;

    Ok(())
}
