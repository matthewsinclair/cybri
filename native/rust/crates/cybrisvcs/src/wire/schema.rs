//! The JSON Schema of a type, in draft 2020-12, with each sub-schema inline
//! and no meta-schema. The schema of a work and the shapes of the tools'
//! params come from here, so they read alike.

use schemars::generate::SchemaSettings;
use schemars::transform::{RecursiveTransform, Transform};
use schemars::{JsonSchema, Schema};
use serde_json::Value;

/// The JSON Schema of `T`, from its types, with its doc comments as its
/// descriptions.
pub fn schema_of<T: JsonSchema>() -> Value {
  root_of::<T>().to_value()
}

/// The shape of `T`: its JSON Schema with no title and no description at
/// any depth. `T`'s doc comments are written for the readers of its code, so
/// a tool that gives this shape adds its own words.
pub fn shape_of<T: JsonSchema>() -> Value {
  let mut schema = root_of::<T>();
  let mut undescribe = RecursiveTransform(|part: &mut Schema| {
    part.remove("title");
    part.remove("description");
  });
  undescribe.transform(&mut schema);
  schema.to_value()
}

/// The root schema of `T`, in the settings of this module.
fn root_of<T: JsonSchema>() -> Schema {
  SchemaSettings::draft2020_12()
    .with(|settings| {
      settings.inline_subschemas = true;
      settings.meta_schema = None;
    })
    .into_generator()
    .into_root_schema_for::<T>()
}
