//! RFC 3339 UTC timestamps with a `Z` suffix on the wire (upstream §8).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serializer};

pub(crate) fn format_z(value: DateTime<Utc>) -> String {
    let text = value.format("%Y-%m-%dT%H:%M:%S%.f").to_string();
    format!("{text}Z")
}

fn parse_z(raw: &str) -> Result<DateTime<Utc>, String> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|value| value.with_timezone(&Utc))
        .map_err(|_| format!("invalid RFC 3339 timestamp {raw:?}"))
}

/// Serde helpers for a required timestamp field.
pub(crate) mod serde_rfc3339_z {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        value: &DateTime<Utc>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format_z(*value))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<DateTime<Utc>, D::Error> {
        let raw = String::deserialize(deserializer)?;
        parse_z(&raw).map_err(serde::de::Error::custom)
    }

    /// Serde helpers for an optional timestamp field.
    pub(crate) mod option {
        use super::*;

        pub(crate) fn serialize<S: Serializer>(
            value: &Option<DateTime<Utc>>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(instant) => serializer.serialize_str(&format_z(*instant)),
                None => serializer.serialize_none(),
            }
        }

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<DateTime<Utc>>, D::Error> {
            Option::<String>::deserialize(deserializer)?
                .as_deref()
                .map(parse_z)
                .transpose()
                .map_err(serde::de::Error::custom)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instant(raw: &str) -> DateTime<Utc> {
        parse_z(raw).expect("valid timestamp")
    }

    #[test]
    fn formats_z_and_preserves_fractions() {
        assert_eq!(
            format_z(instant("2026-12-01T10:00:00+01:00")),
            "2026-12-01T09:00:00Z"
        );
        assert_eq!(
            format_z(instant("2026-12-01T09:00:00.999Z")),
            "2026-12-01T09:00:00.999Z"
        );
        assert!(parse_z("yesterday").is_err());
    }

    #[test]
    fn optional_field_round_trips() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct Sample {
            #[serde(with = "serde_rfc3339_z::option")]
            at: Option<DateTime<Utc>>,
        }
        let some = Sample {
            at: Some(instant("2026-12-01T09:00:00Z")),
        };
        let json = serde_json::to_string(&some).expect("serialize");
        assert_eq!(json, r#"{"at":"2026-12-01T09:00:00Z"}"#);
        assert_eq!(
            serde_json::from_str::<Sample>(&json).expect("deserialize"),
            some
        );

        let none = Sample { at: None };
        let json = serde_json::to_string(&none).expect("serialize");
        assert_eq!(json, r#"{"at":null}"#);
        assert_eq!(
            serde_json::from_str::<Sample>(&json).expect("deserialize"),
            none
        );
    }
}
