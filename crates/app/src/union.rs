//! Tagged unions across the native boundary: a Rust enum whose variants each hold a `#[derive(JsObject)]` struct with a
//! literal `kind` field is, in TypeScript, the union of those object types, which TS narrows on `kind`.

use nsh_core::element::{JsIn, PropError, TsTypes};

/// Declares the union type `name` of `variants` (their TypeScript types) and returns its name.
pub(crate) fn declare(types: &mut TsTypes, name: &'static str, doc: &str, variants: &[String]) -> String {
  types.declare(name, |_| format!("/** {doc} */\nexport type {name} = {};", variants.join(" | ")))
}

/// Decodes one variant of a union.
type Variant<T> = fn(JsIn<'_>) -> Result<T, PropError>;

/// The first variant `value` decodes as; each variant's literal `kind` makes at most one match.
pub(crate) fn first<T>(value: JsIn<'_>, name: &str, decoders: &[Variant<T>]) -> Result<T, PropError> {
  decoders
    .iter()
    .find_map(|decode| decode(value).ok())
    .ok_or_else(|| PropError(format!("not a {name}")))
}
