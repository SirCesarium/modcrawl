//! Metadata types for `plugin.yml`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_saphyr::from_str;

use crate::error::Result;

/// Parses a Bukkit or Spigot `plugin.yml` document.
///
/// # Errors
///
/// Returns an error when the YAML is malformed or does not match the schema.
pub fn parse(input: &str) -> Result<BukkitPluginMetadata> {
    Ok(from_str(input)?)
}

/// Metadata declared by a Bukkit or Spigot plugin in `plugin.yml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BukkitPluginMetadata {
    /// Plugin name.
    pub name: String,
    /// Plugin version.
    pub version: String,
    /// Main plugin class.
    pub main: String,
    /// Supported Minecraft API version.
    #[serde(rename = "api-version")]
    pub api_version: Option<String>,
    /// Whether the plugin supports Folia.
    #[serde(rename = "folia-supported")]
    pub folia_supported: Option<bool>,
    /// Optional dependencies.
    #[serde(default)]
    pub softdepend: Vec<String>,
    /// Load order (`STARTUP`, `POSTWORLD`, or unset).
    pub load: Option<String>,
    /// Author names.
    #[serde(default)]
    pub authors: Vec<String>,
    /// Short description.
    pub description: Option<String>,
    /// Project website URL.
    pub website: Option<String>,
    /// Single author name.
    pub author: Option<String>,
    /// Log prefix.
    pub prefix: Option<String>,
    /// Plugins that must load after this one.
    #[serde(default)]
    pub loadbefore: Vec<String>,
    /// Required dependencies.
    #[serde(default)]
    pub depend: Vec<String>,
    /// Plugin names this plugin provides as aliases.
    #[serde(default)]
    pub provides: Vec<String>,
}

impl fmt::Display for BukkitPluginMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Name:     {}", self.name)?;
        writeln!(f, "Version:  {}", self.version)?;
        if let Some(d) = &self.description {
            writeln!(f, "About:    {d}")?;
        }
        if !self.authors.is_empty() {
            writeln!(f, "Authors:  {}", self.authors.join(", "))?;
        }
        if !self.depend.is_empty() {
            writeln!(f, "Depends:  {}", self.depend.join(", "))?;
        }
        if !self.softdepend.is_empty() {
            writeln!(f, "Soft-Depends: {}", self.softdepend.join(", "))?;
        }
        if !self.loadbefore.is_empty() {
            writeln!(f, "Load-Before:  {}", self.loadbefore.join(", "))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn minimal() {
        let yaml = r#"
name: TestPlugin
version: "1.0.0"
main: com.example.TestPlugin
"#;
        let meta = parse(yaml).unwrap();
        assert_eq!(meta.name, "TestPlugin");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.main, "com.example.TestPlugin");
    }

    #[test]
    fn full() {
        let yaml = r#"
name: TestPlugin
version: "1.0.0"
main: com.example.TestPlugin
description: A test plugin
author: Alice
authors: [Alice, Bob]
website: https://example.com
api-version: "1.20"
folia-supported: true
load: STARTUP
depend: [Vault, WorldEdit]
softdepend: [PlaceholderAPI]
loadbefore: [OtherPlugin]
provides: [AliasPlugin]
prefix: Test
"#;
        let meta = parse(yaml).unwrap();
        assert_eq!(meta.description.as_deref(), Some("A test plugin"));
        assert_eq!(meta.authors, vec!["Alice".to_string(), "Bob".to_string()]);
        assert_eq!(
            meta.depend,
            vec!["Vault".to_string(), "WorldEdit".to_string()]
        );
        assert_eq!(meta.softdepend, vec!["PlaceholderAPI".to_string()]);
        assert_eq!(meta.loadbefore, vec!["OtherPlugin".to_string()]);
        assert_eq!(meta.provides, vec!["AliasPlugin".to_string()]);
        assert_eq!(meta.folia_supported, Some(true));
    }

    #[test]
    fn display_output() {
        let yaml = r#"
name: TestPlugin
version: "1.0.0"
main: com.example.TestPlugin
"#;
        let meta = parse(yaml).unwrap();
        let out = meta.to_string();
        assert!(out.contains("Name:     TestPlugin"));
        assert!(out.contains("Version:  1.0.0"));
    }

    #[test]
    fn display_output_with_all_dependencies() {
        let yaml = r#"
name: TestPlugin
version: "1.0.0"
main: com.example.TestPlugin
depend: [Vault, WorldEdit]
softdepend: [PlaceholderAPI]
loadbefore: [OtherPlugin]
"#;
        let meta = parse(yaml).unwrap();
        let out = meta.to_string();
        assert!(out.contains("Depends:  Vault, WorldEdit"));
        assert!(out.contains("Soft-Depends: PlaceholderAPI"));
        assert!(out.contains("Load-Before:  OtherPlugin"));
    }
}
