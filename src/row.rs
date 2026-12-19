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
// row.rs
//
// Defines the structure containing row data.
//-----------------------------------------------------------------------------

use std::fmt;
use std::sync::Arc;

use crate::column_index::ColumnIndex;
use crate::db_value::DbValue;
use crate::db_value::FromDbValue;
use crate::error::Error;
use crate::metadata::Metadata;

pub enum ColumnData<'a> {
    Borrowed(&'a Option<DbValue>),
    Owned(Option<DbValue>),
}

pub struct Row {
    column_info: Arc<Vec<Metadata>>,
    column_values: Vec<Option<DbValue>>,
}

impl Row {
    /// Creates a new row from the set of column values.
    pub(crate) fn new(
        column_info: &Arc<Vec<Metadata>>,
        column_values: Vec<Option<DbValue>>,
    ) -> Self {
        Self { column_info: Arc::clone(column_info), column_values }
    }

    /// Creates a new empty row with no column values or data.
    pub(crate) fn new_empty() -> Self {
        Self { column_info: Arc::new(Vec::new()), column_values: Vec::new() }
    }

    /// Returns column information for the row.
    pub fn columns(&self) -> &[Metadata] {
        &self.column_info
    }

    /// Returns the value at the given column index, converted to the requested
    /// type. If a reference type is supplied, a reference is provided to the
    /// internal data, if possible. If an owned type is supplied, a copy of
    /// the internal data is made.
    pub fn get<'a, T>(
        &'a self,
        col_index: impl ColumnIndex,
    ) -> Result<T, Error>
    where
        T: FromDbValue<'a>,
    {
        let index = col_index.resolve(&self.column_info)?;
        <T>::from_db_value(ColumnData::Borrowed(&self.column_values[index]))
    }

    /// Returns the array at the given column index as a vector.
    pub fn get_array<'a, T>(
        &'a self,
        col_index: impl ColumnIndex,
    ) -> Result<Vec<T>, Error>
    where
        T: FromDbValue<'a>,
    {
        let index = col_index.resolve(&self.column_info)?;
        <T>::from_db_value_array(ColumnData::Borrowed(
            &self.column_values[index],
        ))
    }

    /// Returns the value at the given column index, converted to the requested
    /// type. Ownership of the data that was stored in the row at the given
    /// column index is transferred to the caller. If this is attempted with a
    /// reference type, an error will take place.
    pub fn take<'a, T>(
        &'a mut self,
        col_index: impl ColumnIndex,
    ) -> Result<T, Error>
    where
        T: FromDbValue<'a>,
    {
        let index = col_index.resolve(&self.column_info)?;
        <T>::from_db_value(ColumnData::Owned(self.column_values[index].take()))
    }

    /// Returns the array at the given column index as a vector.
    pub fn take_array<'a, T>(
        &'a mut self,
        col_index: impl ColumnIndex,
    ) -> Result<Vec<T>, Error>
    where
        T: FromDbValue<'a>,
    {
        let index = col_index.resolve(&self.column_info)?;
        <T>::from_db_value_array(ColumnData::Owned(
            self.column_values[index].take(),
        ))
    }

    /// Transpose the row where each column is an array of values into a vector
    /// of rows. The original row is no longer usable after this process is
    /// complete.
    pub(crate) fn transpose_arrays(self) -> Vec<Self> {
        // extract the column values from the DbValue::Array enum
        let mut columns_iter =
            self.column_values.into_iter().map(|val| match val {
                Some(DbValue::Array(array)) => array,
                _ => unreachable!("returned data is always found in arrays"),
            });

        // create row accumulators based on the first column
        let first_column = match columns_iter.next() {
            Some(col) => col,
            None => return Vec::new(),
        };
        let mut row_accumulators: Vec<Vec<Option<DbValue>>> =
            first_column.into_iter().map(|v| vec![v]).collect();
        for next_column in columns_iter {
            row_accumulators = row_accumulators
                .into_iter()
                .zip(next_column)
                .map(|(mut current_row, next_val)| {
                    current_row.push(next_val);
                    current_row
                })
                .collect();
        }

        // transform the accumulated values into DbRows
        row_accumulators
            .into_iter()
            .map(|v| Self::new(&self.column_info, v))
            .collect()
    }
}

// helper struct used strictly for clean debug formatting
struct DebugColumn<'a> {
    metadata: &'a Metadata,
    value: &'a Option<DbValue>,
}

impl<'a> fmt::Debug for DebugColumn<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "type: {}, val: {:?}", self.metadata.data_type(), self.value)
    }
}

impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("Row");
        for (metadata, value) in
            self.column_info.iter().zip(self.column_values.iter())
        {
            s.field(metadata.name(), &DebugColumn { metadata, value });
        }
        s.finish()
    }
}
