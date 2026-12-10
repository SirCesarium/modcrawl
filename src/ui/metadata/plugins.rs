//! Bukkit, `BungeeCord`, and Paper plugin metadata rendered from YAML.

use crate::core::dep::types::DepKind;
use crate::core::detect_mod_type::{ModType, PluginType};
use crate::core::loaders::bukkit::metadata::BukkitPluginMetadata;
use crate::core::loaders::bungee::metadata::BungeePluginMetadata;
use crate::core::loaders::paper::metadata::PaperPluginMetadata;

use super::{Block, DepRow, push_field};

/// Bukkit/Spigot `plugin.yml`.
pub(super) fn bukkit(m: &BukkitPluginMetadata) -> Vec<Block> {
    let mut fields = Vec::new();

    push_field(&mut fields, "Name", m.name.clone());
    push_field(&mut fields, "Version", m.version.clone());
    push_field(&mut fields, "Main", m.main.clone());
    push_field(
        &mut fields,
        "API Version",
        m.api_version.clone().unwrap_or_default(),
    );

    push_field(
        &mut fields,
        "Description",
        m.description.clone().unwrap_or_default(),
    );

    let authors = if m.authors.is_empty() {
        m.author.clone().unwrap_or_default()
    } else {
        m.authors.join(", ")
    };
    push_field(&mut fields, "Authors", authors);
    push_field(
        &mut fields,
        "Website",
        m.website.clone().unwrap_or_default(),
    );

    vec![Block {
        kind: ModType::Plugin(PluginType::Bukkit),
        title: m.name.clone(),
        fields,
        depends: plugin_depends(m),
    }]
}

/// Bungee's `bungee.yml`.
pub(super) fn bungee(m: &BungeePluginMetadata) -> Vec<Block> {
    let mut fields = Vec::new();

    push_field(&mut fields, "Name", m.name.clone());
    push_field(&mut fields, "Version", m.version.clone());
    push_field(&mut fields, "Main", m.main.clone());
    push_field(
        &mut fields,
        "Description",
        m.description.clone().unwrap_or_default(),
    );

    let authors = if m.authors.is_empty() {
        m.author.clone().unwrap_or_default()
    } else {
        m.authors.join(", ")
    };
    push_field(&mut fields, "Authors", authors);

    let mut depends: Vec<DepRow> = m
        .depends
        .iter()
        .map(|name| DepRow {
            name: name.clone(),
            version: String::new(),
            kind: Some(DepKind::Required),
            side: None,
        })
        .collect();

    depends.extend(m.soft_depends.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::Optional),
        side: None,
    }));

    vec![Block {
        kind: ModType::Plugin(PluginType::Bungee),
        title: m.name.clone(),
        fields,
        depends,
    }]
}

/// Paper's `paper-plugin.yml`.
pub(super) fn paper(m: &PaperPluginMetadata) -> Vec<Block> {
    let mut fields = Vec::new();

    push_field(&mut fields, "Name", m.name.clone());
    push_field(&mut fields, "Version", m.version.clone());
    push_field(&mut fields, "Main", m.main.clone());
    push_field(
        &mut fields,
        "API Version",
        m.api_version.clone().unwrap_or_default(),
    );

    push_field(
        &mut fields,
        "Description",
        m.description.clone().unwrap_or_default(),
    );

    let authors = if m.authors.is_empty() {
        m.author.clone().unwrap_or_default()
    } else {
        m.authors.join(", ")
    };
    push_field(&mut fields, "Authors", authors);
    push_field(
        &mut fields,
        "Website",
        m.website.clone().unwrap_or_default(),
    );
    push_field(&mut fields, "Load", m.load.clone().unwrap_or_default());

    let mut depends = Vec::new();
    if let Some(deps) = &m.dependencies {
        for (name, entry) in &deps.bootstrap {
            let is_after = entry
                .as_ref()
                .and_then(|e| e.load.as_deref())
                .is_some_and(|s| s.eq_ignore_ascii_case("after"));
            let is_required = entry.as_ref().and_then(|e| e.required).unwrap_or(true);
            let kind = if is_after {
                DepKind::LoadBefore
            } else if is_required {
                DepKind::Required
            } else {
                DepKind::Optional
            };
            depends.push(DepRow {
                name: name.clone(),
                version: String::new(),
                kind: Some(kind),
                side: None,
            });
        }
        for (name, entry) in &deps.server {
            let is_after = entry
                .as_ref()
                .and_then(|e| e.load.as_deref())
                .is_some_and(|s| s.eq_ignore_ascii_case("after"));
            let is_required = entry.as_ref().and_then(|e| e.required).unwrap_or(true);
            let kind = if is_after {
                DepKind::LoadBefore
            } else if is_required {
                DepKind::Required
            } else {
                DepKind::Optional
            };
            depends.push(DepRow {
                name: name.clone(),
                version: String::new(),
                kind: Some(kind),
                side: None,
            });
        }
    }

    vec![Block {
        kind: ModType::Plugin(PluginType::Paper),
        title: m.name.clone(),
        fields,
        depends,
    }]
}

/// A plugin's hard, soft, and load-before dependencies as rows.
fn plugin_depends(m: &BukkitPluginMetadata) -> Vec<DepRow> {
    let mut rows: Vec<DepRow> = Vec::new();

    rows.extend(m.depend.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::Required),
        side: None,
    }));

    rows.extend(m.softdepend.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::Optional),
        side: None,
    }));

    rows.extend(m.loadbefore.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::LoadBefore),
        side: None,
    }));

    rows
}
