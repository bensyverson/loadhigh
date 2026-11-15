//! Serde for a scalar type as its source name (`u8`, `px`).

use ldh_tables::Scalar;
use serde::{Deserialize, Deserializer, Serializer};

pub fn serialize<S: Serializer>(ty: &Scalar, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(ty.name())
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Scalar, D::Error> {
    let name = String::deserialize(d)?;
    name.parse()
        .map_err(|_| serde::de::Error::custom(format!("`{name}` is not a scalar type")))
}
