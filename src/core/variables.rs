use std::collections::{BTreeMap, btree_map::Entry};
use std::{fmt, str::FromStr};

use serde_json::Value;

/// User-supplied values exposed under the template's `vars` key.
#[derive(Debug, Default)]
pub struct TemplateVars(BTreeMap<String, Value>);

struct TemplateArgument {
    key: String,
    value: Value,
}

#[derive(Debug)]
pub enum DataError {
    MissingAssignment(String),
    InvalidKey(String),
    InvalidJson {
        key: String,
        source: serde_json::Error,
    },
    DuplicateKey(String),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingAssignment(key) => {
                write!(f, "expected KEY=VALUE or KEY:=JSON for '{key}'")
            }
            Self::InvalidKey(key) => {
                write!(f, "invalid key '{key}', expected [A-Za-z_][A-Za-z0-9_]*")
            }
            Self::InvalidJson { key, source } => write!(f, "invalid JSON for '{key}': {source}"),
            Self::DuplicateKey(key) => write!(f, "duplicate key '{key}'"),
        }
    }
}

impl std::error::Error for DataError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidJson { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl FromStr for TemplateArgument {
    type Err = DataError;

    fn from_str(arg: &str) -> Result<Self, Self::Err> {
        let (left, raw) = arg
            .split_once('=')
            .ok_or_else(|| DataError::MissingAssignment(arg.to_owned()))?;
        let json_key = left.strip_suffix(':');
        let key = json_key.unwrap_or(left);
        let mut bytes = key.bytes();
        if !matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
            || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(DataError::InvalidKey(key.to_owned()));
        }

        let value = if json_key.is_some() {
            serde_json::from_str(raw).map_err(|source| DataError::InvalidJson {
                key: key.to_owned(),
                source,
            })?
        } else {
            Value::String(raw.to_owned())
        };
        Ok(Self {
            key: key.to_owned(),
            value,
        })
    }
}

impl TemplateVars {
    /// Parse assignments in command-line order, rejecting the first repeated key.
    pub fn parse(args: impl IntoIterator<Item = impl AsRef<str>>) -> Result<Self, DataError> {
        let mut values = BTreeMap::new();
        for arg in args {
            let TemplateArgument { key, value } = arg.as_ref().parse()?;
            match values.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
                Entry::Occupied(entry) => return Err(DataError::DuplicateKey(entry.key().clone())),
            }
        }
        Ok(Self(values))
    }

    pub(crate) fn as_map(&self) -> &BTreeMap<String, Value> {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn string_assignments_preserve_everything_after_the_first_equals() {
        let vars =
            TemplateVars::parse(["url= a=b:=c ", "empty=", "flag=false", "Flag=1.0"]).unwrap();
        assert_eq!(vars.0["url"], " a=b:=c ");
        assert_eq!(vars.0["empty"], "");
        assert_eq!(vars.0["flag"], "false");
        assert_eq!(vars.0["Flag"], "1.0");
    }

    #[test]
    fn json_assignments_keep_their_types() {
        let vars = TemplateVars::parse([
            r#"_db2:={"port":5432,"users":["a","b"]}"#,
            "enabled:=false",
            "owner:=null",
            r#"query:="a=b""#,
        ])
        .unwrap();
        assert_eq!(vars.0["_db2"], json!({"port": 5432, "users": ["a", "b"]}));
        assert_eq!(vars.0["enabled"], false);
        assert_eq!(vars.0["owner"], Value::Null);
        assert_eq!(vars.0["query"], "a=b");
    }

    #[test]
    fn rejects_invalid_keys_and_json() {
        for arg in ["=a", ":=1", "1key=x", "db.host=x", "a-b=x", "a b=x", "é=x"] {
            assert!(
                matches!(TemplateVars::parse([arg]), Err(DataError::InvalidKey(_))),
                "{arg}"
            );
        }
        for arg in ["key:=", "key:=value", "key:=[1,]", "key:=1 2"] {
            assert!(
                matches!(
                    TemplateVars::parse([arg]),
                    Err(DataError::InvalidJson { .. })
                ),
                "{arg}"
            );
        }
    }

    #[test]
    fn rejects_repeated_keys_in_either_form() {
        for arg in ["version=2", "version:=2"] {
            assert!(matches!(
                TemplateVars::parse(["version=1", arg]),
                Err(DataError::DuplicateKey(key)) if key == "version"
            ));
        }
    }
}
