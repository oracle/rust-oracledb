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
// db_object.rs
//
// Shows how to create, insert and fetch a database object.
//-----------------------------------------------------------------------------

mod common;

fn main() -> Result<(), oracledb::Error> {
    let config = common::get_sample_config()?;
    let connection = oracledb::connect(config)?;

    // Create the named object type used by the table column.
    let _type_guard = common::create_object_type(
        &connection,
        "RSO_EXAMPLES_OBJECT_DATA",
        "object (name varchar2(100), age number)",
    )?;

    // Create a table with a column of the object type.
    let _table_guard = common::create_table(
        &connection,
        "rso_examples_object_table",
        "id number primary key, obj RSO_EXAMPLES_OBJECT_DATA",
    )?;

    // Bind an object value into the object column.
    let object_type = connection.get_type("RSO_EXAMPLES_OBJECT_DATA")?;
    let mut obj = object_type.new_object()?;
    obj.set("NAME", "Alice")?;
    obj.set("AGE", 30)?;

    let id = 1;
    connection.execute(
        "insert into rso_examples_object_table (id, obj) values (:1, :2)",
        &[&id, &obj],
    )?;
    connection.commit()?;

    // Fetch the object, check its type, and read its attributes.
    let mut row = connection.query_row(
        "select obj from rso_examples_object_table where id = :1",
        &[&id],
    )?;
    let obj: oracledb::DbObject = row.take(0)?;
    let obj_type = obj.db_object_type();
    println!("object type: {}", obj_type.fqn());

    let name: &str = obj.get("NAME")?;
    let age: i32 = obj.get("AGE")?;
    println!("name: {name}, age: {age}");

    Ok(())
}
