use std::collections::BTreeMap;

use serde::{Deserialize, de::DeserializeOwned};

/// Optional help for a template. The text never supplies values to the renderer.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TypeDoc {
    pub description: String,
    pub vars: BTreeMap<String, String>,
}

/// Read only the documentation section, independently of Git profile settings.
pub fn type_docs(text: &str) -> Result<BTreeMap<String, TypeDoc>, String> {
    #[derive(Deserialize)]
    struct Config {
        #[serde(default)]
        types: BTreeMap<String, TypeDoc>,
    }

    Ok(parse::<Config>(text)?.types)
}

pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|error: toml::de::Error| {
        // Keep configuration lines (which may contain secrets) out of diagnostics.
        let line = error
            .span()
            .map(|span| text[..span.start].matches('\n').count() + 1);
        let location = line.map_or(String::new(), |n| format!(" near line {n}"));
        format!("invalid TOML{location}: {}", error.message())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_and_variables_are_independently_optional() {
        let docs = type_docs(
            r#"
            [types.cli]
            description = "Rust CLI"
            [types."web.app".vars]
            title = "Page title"
            [git]
            default = "missing"
        "#,
        )
        .unwrap();
        assert_eq!(docs["cli"].description, "Rust CLI");
        assert!(docs["cli"].vars.is_empty());
        assert!(docs["web.app"].description.is_empty());
        assert_eq!(docs["web.app"].vars["title"], "Page title");
        assert!(type_docs("").unwrap().is_empty());
    }
}
