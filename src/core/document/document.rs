/*
 * Licensed to the Apache Software Foundation (ASF) under one or more
 * contributor license agreements.  See the NOTICE file distributed with
 * this work for additional information regarding copyright ownership.
 * The ASF licenses this file to You under the Apache License, Version 2.0
 * (the "License"); you may not use this file except in compliance with
 * the License.  You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
use std::borrow::Cow;
use std::fmt;
use std::vec::IntoIter;

use crate::core::document::fields::Fields;
use crate::core::index::BinaryValueEnum;
use crate::core::index::indexable_field::IndexableField;
use crate::core::util::error::lucene_error::Result;

/// Documents are the unit of indexing and search.
///
/// A Document is a set of fields. Each field has a name and a textual value. A
/// field may be
/// [`IndexableFieldType::stored`](crate::core::index::indexable_field_type::IndexableFieldType::stored) with the document, in which case it is returned with search hits
/// on the document. Thus each document should typically contain one or more
/// stored fields which uniquely identify it.
///
/// Note that fields which are *not*
/// [`IndexableFieldType::stored`](crate::core::index::indexable_field_type::IndexableFieldType::stored)
/// are *not* available in documents retrieved from the index, e.g. with
/// [`ScoreDoc::doc`](crate::core::search::score_doc::ScoreDoc) or
/// [`StoredFields::document(i32)`](crate::core::index::stored_fields::StoredFields::document).
pub struct Document {
  fields: Vec<Fields>,
}
impl Default for Document {
  fn default() -> Self {
    Self::new()
  }
}

impl Document {
  /// Constructs a new document with no fields.
  pub fn new() -> Self {
    Document { fields: Vec::new() }
  }
  /// Adds a field to a document. Several fields may be added with the same
  /// name. In this case, if the fields are indexed, their text is treated
  /// as though appended for the purposes of search.
  ///
  /// Adding a field changes this document before indexing. To update an
  /// indexed document, delete it from the index and add the new version.
  #[inline(always)]
  pub fn add<T>(&mut self, field: T)
  where
    T: Into<Fields>,
  {
    let field = field.into();
    if self.fields.capacity() == 0 {
      self.fields.reserve_exact(10);
    }
    self.fields.push(field);
  }
  /// Removes the field with the specified name from the document. If multiple
  /// fields exist with this name, this method removes the first field
  /// that has been added. If there is no field with the specified name,
  /// the document remains unchanged.
  ///
  /// Removing fields changes this document before indexing. To update an
  /// indexed document, delete it from the index and add the new version.
  pub fn remove_field(&mut self, name: &str) {
    if let Some(index) = self.fields.iter().position(|field| field.name() == name) {
      self.fields.remove(index);
    }
  }
  /// Removes all fields with the given name from the document. If there is no
  /// field with the specified name, the document remains unchanged.
  ///
  /// Removing fields changes this document before indexing. To update an
  /// indexed document, delete it from the index and add the new version.
  pub fn remove_fields(&mut self, name: &str) {
    self.fields.retain(|field| field.name() != name);
  }
  /// Returns the binary values of all fields with the given name.
  /// A document without matching binary values returns an empty vector.
  ///
  /// # Parameters
  /// - `name`: the name of the field
  ///
  /// # Returns
  /// A vector of binary field values.
  pub fn get_binary_values(&self, name: &str) -> Result<Vec<BinaryValueEnum<'_>>> {
    let mut result = Vec::new();

    for field in &self.fields {
      if field.name() == name {
        match field.binary_value() {
          Ok(Some(bytes)) => result.push(bytes),
          Ok(None) => continue,
          Err(e) => return Err(e),
        }
      }
    }
    Ok(result)
  }
  /// Returns the binary value of the first field with the given name.
  /// Returns `None` if that field has no binary value or no field matches.
  ///
  /// # Parameters
  /// - `name`: the name of the field.
  ///
  /// # Returns
  /// The binary field value, or `None` if no matching field is found.
  pub fn get_binary_value(&self, name: &str) -> Result<Option<BinaryValueEnum<'_>>> {
    for field in &self.fields {
      if field.name() == name {
        return match field.binary_value() {
          Ok(Some(bytes)) => Ok(Some(bytes)),
          Ok(None) => Ok(None),
          Err(e) => Err(e),
        };
      }
    }
    Ok(None)
  }
  /// Returns a field with the given name if any exist in this document, or
  /// `None`. If multiple fields exist with this name, this method returns
  /// the first value added.
  ///
  /// # Parameters
  /// - `name`: the name of the field.
  ///
  /// # Returns
  /// A borrowed field, or `None` if no field matches.
  pub fn get_field(&self, name: &str) -> Option<&Fields> {
    self.fields.iter().find(|field| field.name() == name)
  }

  /// Returns a mutable field with the given name if any exist in this document, or
  /// `None`. If multiple fields exist with this name, this method returns
  /// the first value added.
  pub fn get_field_mut(&mut self, name: &str) -> Option<&mut Fields> {
    self.fields.iter_mut().find(|field| field.name() == name)
  }

  /// Returns borrowed fields with the given name as a vector.
  /// A document without matching fields returns an empty vector.
  ///
  /// # Parameters
  /// - `name`: the name of the field.
  ///
  /// # Returns
  /// A vector of references to matching fields.
  pub fn get_fields_with_name(&self, name: &str) -> Vec<&Fields> {
    self
      .fields
      .iter()
      .filter(|field| field.name() == name)
      .collect()
  }

  /// Borrows the slice of all fields in the document.
  ///
  /// # Note
  /// Fields that are not stored are not available in documents retrieved from
  /// the index, for example when using
  /// [`StoredFields::document`](crate::core::index::stored_fields::StoredFields::document).
  pub fn get_fields(&self) -> &[Fields] {
    &self.fields
  }
  /// Returns all string values for fields with the given name.
  /// A numeric [`StoredField`](crate::core::document::stored_field::StoredField) yields its
  /// string representation. Use [`Self::get_fields_with_name`] to retrieve the fields themselves.
  ///
  /// # Parameters
  /// - `name`: the name of the field.
  ///
  /// # Returns
  /// A vector of borrowed or owned strings. A document without matching string values
  /// returns an empty vector.
  pub fn get_values(&self, name: &str) -> Result<Vec<Cow<'_, str>>> {
    let mut result = Vec::new();
    for field in &self.fields {
      if field.name() == name {
        match field.string_value() {
          Ok(Some(value)) => result.push(value),
          Ok(None) => continue,
          Err(e) => return Err(e),
        }
      }
    }
    Ok(result)
  }
  /// Returns the string value of the field with the given name if any exist
  /// in this document, or `None`. If multiple fields exist with this
  /// name, this method returns the first value added. If only binary
  /// fields with this name exist, returns `None`. For a numeric
  /// [`StoredField`](crate::core::document::stored_field::StoredField), it returns the string value of the number. To get the
  /// actual numeric field instance, use [`Self::get_field`].
  ///
  /// # Parameters
  /// - `name`: the name of the field.
  ///
  /// # Returns
  /// An `Option<Cow<str>>`,  `None` means no string value is found (e.g.,
  /// for binary fields).
  pub fn get(&self, name: &str) -> Result<Option<Cow<'_, str>>> {
    for field in &self.fields {
      if field.name() == name {
        return match field.string_value() {
          Ok(Some(value)) => Ok(Some(value)),
          Ok(None) => Ok(None),
          Err(e) => Err(e),
        };
      }
    }
    Ok(None)
  }
  /// Removes all the fields from document.
  pub fn clear(&mut self) {
    self.fields.clear();
  }
}

impl fmt::Display for Document {
  /// Prints the fields of a document for human consumption.
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}<", std::any::type_name::<Self>())?;
    for (i, field) in self.fields.iter().enumerate() {
      write!(f, "{field}")?;
      if i != self.fields.len() - 1 {
        write!(f, " ")?;
      }
    }

    write!(f, ">")
  }
}
impl IntoIterator for Document {
  type Item = Fields;
  type IntoIter = IntoIter<Fields>;

  fn into_iter(self) -> Self::IntoIter {
    self.fields.into_iter()
  }
}
impl<'a> IntoIterator for &'a Document {
  type Item = &'a Fields;
  type IntoIter = std::slice::Iter<'a, Fields>;

  fn into_iter(self) -> Self::IntoIter {
    self.fields.iter()
  }
}

impl<'a> IntoIterator for &'a mut Document {
  type Item = &'a mut Fields;
  type IntoIter = std::slice::IterMut<'a, Fields>;

  fn into_iter(self) -> Self::IntoIter {
    self.fields.iter_mut()
  }
}
