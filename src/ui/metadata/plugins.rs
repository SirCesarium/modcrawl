//! Bukkit, `BungeeCord`, and Paper plugin metadata rendered from YAML.

use crate::core::dep::types::{DepKind, LoadOrder};
use crate::core::detect_mod_type::{ModType, PluginType};
use crate::core::loaders::bukkit::metadata::BukkitPluginMetadata;
use crate::core::loaders::bungee::metadata::BungeePluginMetadata;
use crate::core::loaders::paper::metadata::{PaperDependencyEntry, PaperPluginMetadata};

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
    push_field(&mut fields, "Provides", m.provides.join(", "));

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
            load_order: None,
            side: None,
        })
        .collect();

    depends.extend(m.soft_depends.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::Optional),
        load_order: None,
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
    push_field(&mut fields, "Provides", m.provides.join(", "));

    let mut depends = Vec::new();
    if let Some(deps) = &m.dependencies {
        for (name, entry) in &deps.bootstrap {
            depends.push(paper_dep_row(name, entry.as_ref()));
        }
        for (name, entry) in &deps.server {
            depends.push(paper_dep_row(name, entry.as_ref()));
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
        load_order: None,
        side: None,
    }));

    rows.extend(m.softdepend.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::Optional),
        load_order: None,
        side: None,
    }));

    rows.extend(m.loadbefore.iter().map(|name| DepRow {
        name: name.clone(),
        version: String::new(),
        kind: Some(DepKind::LoadOrder),
        load_order: Some(LoadOrder::Before),
        side: None,
    }));

    rows
}

/// One Paper dependency row: requiredness and load order are independent.
fn paper_dep_row(name: &str, entry: Option<&PaperDependencyEntry>) -> DepRow {
    let is_required = entry.and_then(|e| e.required).unwrap_or(true);
    // Paper's `load` describes the dependency relative to this plugin.
    let load_order = match entry.and_then(|e| e.load.as_deref()) {
        Some(load) if load.eq_ignore_ascii_case("before") => Some(LoadOrder::After),
        Some(load) if load.eq_ignore_ascii_case("after") => Some(LoadOrder::Before),
        _ => None,
    };

    DepRow {
        name: name.to_owned(),
        version: String::new(),
        kind: Some(if is_required {
            DepKind::Required
        } else {
            DepKind::Optional
        }),
        load_order,
        side: None,
    }
}
