use nsh_core::element::{JsIn, PropError, TsTypes};

pub(crate) fn declare(types: &mut TsTypes, name: &'static str, doc: &str, variants: &[String]) -> String {
  types.declare(name, |_| format!("/** {doc} */\nexport type {name} = {};", variants.join(" | ")))
}

type Variant<T> = fn(JsIn<'_>) -> Result<T, PropError>;

pub(crate) fn first<T>(value: JsIn<'_>, name: &str, decoders: &[Variant<T>]) -> Result<T, PropError> {
  decoders
    .iter()
    .find_map(|decode| decode(value).ok())
    .ok_or_else(|| PropError(format!("not a {name}")))
}
