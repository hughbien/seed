use std::{fmt, str::FromStr};

/// The name of the new directory in the working directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectName(String);

/// The name of a template directory under ~/.seed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateName(String);

#[derive(Debug)]
pub struct NameError;

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected a single directory name, such as 'my-project'")
    }
}

impl std::error::Error for NameError {}

fn validate_name(s: &str) -> Result<(), NameError> {
    let drive_prefix = matches!(s.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if matches!(s, "" | "." | "..") || s.contains(['/', '\\', '\0']) || drive_prefix {
        return Err(NameError);
    }
    Ok(())
}

impl FromStr for ProjectName {
    type Err = NameError;

    fn from_str(s: &str) -> Result<Self, NameError> {
        validate_name(s)?;
        Ok(Self(s.to_owned()))
    }
}

impl FromStr for TemplateName {
    type Err = NameError;

    fn from_str(s: &str) -> Result<Self, NameError> {
        validate_name(s)?;
        Ok(Self(s.to_owned()))
    }
}

impl ProjectName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TemplateName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_preserve_the_original_spelling() {
        for name in ["hello_world", "my-project", "café app", ".config", "v1.2"] {
            assert_eq!(name.parse::<ProjectName>().unwrap().as_str(), name);
            assert_eq!(name.parse::<TemplateName>().unwrap().as_str(), name);
        }
    }

    #[test]
    fn names_must_be_single_directory_components() {
        for name in [
            "", ".", "..", "/tmp", "a/b", "a/", "./a", "../b", r"a\b", r"C:\a", "d:app", "a\0b",
        ] {
            assert!(name.parse::<ProjectName>().is_err(), "{name:?}");
            assert!(name.parse::<TemplateName>().is_err(), "{name:?}");
        }
    }
}
