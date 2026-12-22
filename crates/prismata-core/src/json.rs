//! A JSON value that can live in a `static`: how generated code carries a file
//! of core's whose shape is richer than a typed struct yet says (the surface
//! recipes: CSS declarations, pseudo-element layers, fallback and variant
//! branches). Hand-written views type what they read from it.

/// A JSON value, borrowed for `'static`. Objects keep core's key order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Json {
    /// `null`
    Null,
    /// A boolean.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string.
    Text(&'static str),
    /// An array.
    Array(&'static [Json]),
    /// An object, in core's key order.
    Object(&'static [(&'static str, Json)]),
}

impl Json {
    /// The member `key` of an object; `None` for a missing key or a value
    /// that is not an object.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&'static Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The text, if this is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&'static str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The number, if this is one.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// The members, if this is an object.
    #[must_use]
    pub fn as_object(&self) -> Option<&'static [(&'static str, Json)]> {
        match self {
            Json::Object(pairs) => Some(pairs),
            _ => None,
        }
    }

    /// The items, if this is an array.
    #[must_use]
    pub fn as_array(&self) -> Option<&'static [Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// Whether this is `null`.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }
}
