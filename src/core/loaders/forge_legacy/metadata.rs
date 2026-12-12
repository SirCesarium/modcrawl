//! Metadata types for `mcmod.info`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, from_str};

use crate::error::Result;

/// Parses a legacy `mcmod.info` document.
///
/// # Errors
///
/// Returns an error when the JSON is malformed or does not match the schema.
pub fn parse(input: &str) -> Result<ForgeLegacyMetadata> {
    Ok(from_str(input)?)
}

/// Every mod entry declared by an `mcmod.info` file.
pub type ForgeLegacyMetadata = Vec<ForgeLegacyModEntry>;

/// One mod entry inside a legacy `mcmod.info` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ForgeLegacyModEntry {
    /// Mod identifier.
    pub modid: String,
    /// Display name.
    pub name: Option<String>,
    /// Short description.
    pub description: Option<String>,
    /// Mod version.
    pub version: Option<String>,
    /// Target Minecraft version.
    pub mcversion: Option<String>,
    /// Project URL.
    pub url: Option<String>,
    /// Update manifest URL.
    #[serde(rename = "updateUrl")]
    pub update_url: Option<String>,
    /// Author names.
    #[serde(default)]
    #[serde(rename = "authorList")]
    pub author_list: Vec<String>,
    /// Additional credits text.
    pub credits: Option<String>,
    /// Archive-relative logo path.
    #[serde(rename = "logoFile")]
    pub logo_file: Option<String>,
    /// Screenshot URLs or objects.
    #[serde(default)]
    pub screenshots: Vec<Value>,
    /// Required mod identifiers.
    #[serde(default)]
    pub dependencies: Vec<String>,
    /// Parent mod identifier.
    pub parent: Option<String>,
    /// Author names in the alternate spelling.
    #[serde(default)]
    pub authors: Vec<String>,
}

/// Formats every legacy mod entry separated by `---` rules.
pub struct ForgeLegacyDisplay<'a>(
    /// Entries to render.
    pub &'a [ForgeLegacyModEntry],
);

impl fmt::Display for ForgeLegacyModEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Mod ID:   {}", self.modid)?;
        if let Some(n) = &self.name {
            writeln!(f, "Name:     {n}")?;
        }
        if let Some(d) = &self.description {
            writeln!(f, "About:    {d}")?;
        }
        if let Some(v) = &self.version {
            writeln!(f, "Version:  {v}")?;
        }
        if let Some(mv) = &self.mcversion {
            writeln!(f, "MC:       {mv}")?;
        }
        if !self.author_list.is_empty() {
            writeln!(f, "Authors:  {}", self.author_list.join(", "))?;
        }
        if !self.dependencies.is_empty() {
            writeln!(f, "Deps:     {}", self.dependencies.join(", "))?;
        }
        Ok(())
    }
}

impl fmt::Display for ForgeLegacyDisplay<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, e) in self.0.iter().enumerate() {
            if i > 0 {
                writeln!(f, "---")?;
            }
            write!(f, "{e}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn single_entry() {
        let json = r#"[{
            "modid": "testmod",
            "name": "Test Mod",
            "version": "1.0.0",
            "mcversion": "1.20.1",
            "description": "A test mod"
        }]"#;
        let meta = parse(json).unwrap();
        assert_eq!(meta.len(), 1);
        assert_eq!(meta[0].modid, "testmod");
        assert_eq!(meta[0].name.as_deref(), Some("Test Mod"));
        assert_eq!(meta[0].version.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn multiple_entries() {
        let json = r#"[
            {"modid": "mod_a", "version": "1.0"},
            {"modid": "mod_b", "version": "2.0", "dependencies": ["mod_a"]}
        ]"#;
        let meta = parse(json).unwrap();
        assert_eq!(meta.len(), 2);
        assert_eq!(meta[1].dependencies, vec!["mod_a"]);
    }

    #[test]
    fn display_output() {
        let json = r#"[{
            "modid": "testmod",
            "name": "Test Mod",
            "version": "1.0.0"
        }]"#;
        let meta = parse(json).unwrap();
        let out = ForgeLegacyDisplay(&meta).to_string();
        assert!(out.contains("Mod ID:   testmod"));
        assert!(out.contains("Name:     Test Mod"));
        assert!(out.contains("Version:  1.0.0"));
    }
}
