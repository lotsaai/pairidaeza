//! Objects keyed by string across the native boundary.

use std::collections::BTreeMap;

use nsh_core::{
  element::{JsHost, JsIn, JsOwned, PropError, TsTypes},
  prelude::*,
};
use serde::{Deserialize, Serialize};

/// An object of `V` by string key, which TypeScript reads as `Record<string, V>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StringRecord<V>(pub BTreeMap<String, V>);

impl<V: JsValue> JsValue for StringRecord<V> {
  fn ts_type(types: &mut TsTypes) -> String {
    format!("Record<string, {}>", V::ts_type(types))
  }

  fn from_js(value: JsIn<'_>) -> Result<Self, PropError> {
    let mut out = BTreeMap::new();
    for key in value.keys()? {
      let item = value.field(&key)?;
      let decoded = V::from_js(item.get()).map_err(|e| PropError(format!("{key}: {e}")))?;
      out.insert(key, decoded);
    }
    Ok(Self(out))
  }

  fn to_js<'a>(&self, host: &'a dyn JsHost) -> Result<JsOwned<'a>, PropError> {
    let object = JsOwned::new(host, host.new_object()?);
    for (key, item) in &self.0 {
      host.set_field(object.get().raw(), key, item.to_js(host)?.into_raw())?;
    }
    Ok(object)
  }
}
