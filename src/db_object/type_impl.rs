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
// type_impl.rs
//
// Implementation details for database object types.
//-----------------------------------------------------------------------------

use std::fmt;
use std::sync::Arc;
use std::sync::OnceLock;

use super::AssociativeArray;
use super::DbObject;
use super::NestedTable;
use super::Varray;
use crate::error::Error;
use crate::metadata::Metadata;

const TTC_OBJ_ASSOCIATIVE_ARRAY: u8 = 1;
const TTC_OBJ_NESTED_TABLE: u8 = 2;
const TTC_OBJ_VARRAY: u8 = 3;

/// Identifies a database object type by its qualified name.
#[derive(Clone, Debug)]
pub(crate) struct DbObjectTypeIdentity {
    pub(crate) name: String,
    pub(crate) package_name: Option<String>,
    pub(crate) schema: String,
}

impl DbObjectTypeIdentity {
    /// Reports whether the identity refers to the built-in XML type.
    pub(crate) fn is_xmltype(&self) -> bool {
        self.schema == "SYS"
            && self.package_name.is_none()
            && self.name == "XMLTYPE"
    }

    /// Returns a quoted name suitable for database type discovery.
    pub(crate) fn lookup_name(&self) -> String {
        let (name, suffix) = match self.name.strip_suffix("%ROWTYPE") {
            Some(name) => (name, "%ROWTYPE"),
            None => (self.name.as_str(), ""),
        };
        let schema = self.schema.replace('"', "\"\"");
        let name = name.replace('"', "\"\"");
        match &self.package_name {
            Some(package) => {
                let package = package.replace('"', "\"\"");
                format!("\"{schema}\".\"{package}\".\"{name}\"{suffix}")
            }
            None => format!("\"{schema}\".\"{name}\"{suffix}"),
        }
    }

    /// Returns the fully qualified database object type name.
    pub(super) fn fqn(&self) -> String {
        match &self.package_name {
            Some(package) => {
                format!("{}.{package}.{}", self.schema, self.name)
            }
            None => format!("{}.{}", self.schema, self.name),
        }
    }
}

/// Describes a named object or collection type.
///
/// Discovery completes the metadata before returning a shared type handle.
/// Metadata retains shared handles to nested types after the connection
/// closes.
pub struct DbObjectType {
    body: OnceLock<DbObjectTypeBody>,
    identity: DbObjectTypeIdentity,
}

/// Metadata populated once discovery has decoded a type.
pub(super) struct DbObjectTypeBody {
    pub(super) max_elements: u32,
    pub(super) attrs: Arc<Vec<Metadata>>,
    pub(super) element: Option<Metadata>,
    pub(super) oid: Vec<u8>,
    pub(super) version: u16,
    pub(super) collection_type: Option<u8>,
}

impl fmt::Debug for DbObjectType {
    /// Formats the identity without traversing nested metadata.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DbObjectType").field("fqn", &self.fqn()).finish()
    }
}

impl DbObjectType {
    /// Returns the body completed before the public handle is returned.
    fn body(&self) -> &DbObjectTypeBody {
        self.body.get().expect("get_type completes all reachable metadata")
    }

    /// Reports whether discovery has populated this type's own metadata.
    pub(crate) fn is_fully_populated(&self) -> bool {
        self.body.get().is_some()
    }

    /// Returns the quoted name used to discover this type.
    pub(super) fn lookup_name(&self) -> String {
        self.identity.lookup_name()
    }

    /// Returns the maximum number of elements declared for a VARRAY.
    pub(super) fn max_elements(&self) -> u32 {
        self.body().max_elements
    }

    /// Creates an identity whose body will be populated during discovery.
    pub(super) fn new_internal(identity: DbObjectTypeIdentity) -> Self {
        Self { identity, body: OnceLock::new() }
    }

    /// Returns the type OID used in metadata descriptors.
    pub(crate) fn oid(&self) -> &[u8] {
        &self.body().oid
    }

    /// Publishes the type's attribute and collection element metadata once.
    pub(super) fn set_body(
        &self,
        body: DbObjectTypeBody,
    ) -> Result<(), Error> {
        self.body.set(body).map_err(|_| Error::unexpected_result())
    }

    /// Returns shared attribute metadata for object rows.
    pub(super) fn shared_attributes(&self) -> &Arc<Vec<Metadata>> {
        &self.body().attrs
    }

    /// Returns the type version used in metadata descriptors.
    pub(crate) fn version(&self) -> u16 {
        self.body().version
    }

    /// Returns the attributes in declaration order.
    pub fn attributes(&self) -> &[Metadata] {
        &self.body().attrs
    }

    /// Returns collection element metadata, or None for a record type.
    pub fn element_metadata(&self) -> Option<&Metadata> {
        self.body().element.as_ref()
    }

    /// Returns the fully qualified database object type name.
    pub fn fqn(&self) -> String {
        self.identity.fqn()
    }

    /// Returns whether this type is a PL/SQL index-by table.
    pub fn is_associative_array(&self) -> bool {
        self.body().collection_type == Some(TTC_OBJ_ASSOCIATIVE_ARRAY)
    }

    /// Reports whether the resolved type is a collection.
    pub fn is_collection(&self) -> bool {
        self.body().element.is_some()
    }

    /// Reports whether this type is a nested table.
    pub fn is_nested_table(&self) -> bool {
        self.body().collection_type == Some(TTC_OBJ_NESTED_TABLE)
    }

    /// Reports whether this type is an object or record.
    pub fn is_object(&self) -> bool {
        !self.is_collection()
    }

    /// Returns whether this type is a VARRAY.
    pub fn is_varray(&self) -> bool {
        self.body().collection_type == Some(TTC_OBJ_VARRAY)
    }

    /// Returns the database type name.
    pub fn name(&self) -> &str {
        &self.identity.name
    }

    /// Creates an empty associative array of this type.
    pub fn new_associative_array(
        self: &Arc<Self>,
    ) -> Result<AssociativeArray, Error> {
        if self.is_associative_array() {
            Ok(AssociativeArray::new_empty(self))
        } else {
            Err(Error::unsupported_conversion(&self.fqn(), "AssociativeArray"))
        }
    }

    /// Creates an empty nested table of this type.
    pub fn new_nested_table(self: &Arc<Self>) -> Result<NestedTable, Error> {
        if self.is_nested_table() {
            Ok(NestedTable::new_empty(self))
        } else {
            Err(Error::unsupported_conversion(&self.fqn(), "NestedTable"))
        }
    }

    /// Creates a new object with NULL attributes.
    pub fn new_object(self: &Arc<Self>) -> Result<DbObject, Error> {
        if self.is_collection() {
            Err(Error::unsupported_conversion("collection", "object"))
        } else {
            Ok(DbObject::new_empty(self))
        }
    }

    /// Creates an empty VARRAY of this type.
    pub fn new_varray(self: &Arc<Self>) -> Result<Varray, Error> {
        if self.is_varray() {
            Ok(Varray::new_empty(self))
        } else {
            Err(Error::unsupported_conversion(&self.fqn(), "Varray"))
        }
    }

    /// Returns the owning package name, when applicable.
    pub fn package_name(&self) -> Option<&str> {
        self.identity.package_name.as_deref()
    }

    /// Returns the owning schema name.
    pub fn schema(&self) -> &str {
        &self.identity.schema
    }
}

impl PartialEq for DbObjectType {
    /// Compares the identity of cached type instances.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
