//! Fabric and Quilt metadata rendered from JSON.

use serde_json::Value;

use crate::core::dep::types::DepKind;
use crate::core::detect_mod_type::ModType;
use crate::core::loaders::fabric::metadata::FabricModMetadata;
use crate::core::loaders::quilt::metadata::{
    QuiltDepEntry, QuiltLoader, QuiltModMetadata, QuiltVersions, StringOrList,
};

use super::{Block, DepRow, join_authors, push_field, version_string};

/// Map a serde `Value` into a displayable author name.
fn author_name(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Object(map) => map.get("name").and_then(Value::as_str).map(str::to_owned),
        _ => None,
    }
}

/// Fabric's `fabric.mod.json`.
pub(super) fn fabric(m: &FabricModMetadata) -> Vec<Block> {
    let mut fields = Vec::new();

    push_field(&mut fields, "ID", m.id.clone());
    push_field(&mut fields, "Version", m.version.clone());
    push_field(&mut fields, "Provides", m.provides.join(", "));
    push_field(
        &mut fields,
        "Description",
        m.description.clone().unwrap_or_default(),
    );

    let authors: Vec<String> = m.authors.iter().filter_map(author_name).collect();
    push_field(&mut fields, "Authors", join_authors(&authors));

    push_field(
        &mut fields,
        "License",
        m.license.clone().unwrap_or_default(),
    );
    push_field(
        &mut fields,
        "Environment",
        m.environment.clone().unwrap_or_default(),
    );

    if let Some(contact) = &m.contact {
        push_field(
            &mut fields,
            "Sources",
            contact.sources.clone().unwrap_or_default(),
        );
        push_field(
            &mut fields,
            "Homepage",
            contact.homepage.clone().unwrap_or_default(),
        );
    }

    let title = m.name.clone().unwrap_or_else(|| m.id.clone());

    vec![Block {
        kind: ModType::Fabric,
        title,
        fields,
        depends: fabric_depends(m),
    }]
}

/// Fabric's `depends` map as rows.
fn fabric_depends(m: &FabricModMetadata) -> Vec<DepRow> {
    m.depends
        .iter()
        .map(|(name, range)| DepRow {
            name: name.clone(),
            version: version_string(range),
            kind: Some(DepKind::Required),
            load_order: None,
            side: None,
        })
        .collect()
}

/// Quilt's `quilt.mod.json`.
pub(super) fn quilt(m: &QuiltModMetadata) -> Vec<Block> {
    let loader = &m.quilt_loader;
    let meta = &loader.metadata;
    let mut fields = Vec::new();

    push_field(&mut fields, "ID", loader.id.clone());
    push_field(
        &mut fields,
        "Provides",
        loader
            .provides
            .iter()
            .map(|provided| provided.id().to_owned())
            .collect::<Vec<_>>()
            .join(", "),
    );
    push_field(&mut fields, "Name", meta.name.clone().unwrap_or_default());
    push_field(
        &mut fields,
        "Version",
        loader.version.clone().unwrap_or_default(),
    );
    push_field(
        &mut fields,
        "Description",
        meta.description.clone().unwrap_or_default(),
    );
    push_field(
        &mut fields,
        "License",
        meta.license
            .as_ref()
            .map_or_else(String::new, StringOrList::join),
    );
    let environment = m
        .minecraft
        .as_ref()
        .and_then(|mc| mc.environment.as_deref())
        .or(m.environment.as_deref())
        .or(loader.environment.as_deref())
        .unwrap_or_default();
    push_field(&mut fields, "Environment", environment.to_owned());

    let contributors: Vec<String> = meta
        .contributors
        .iter()
        .map(|(name, role)| {
            if role.is_empty() {
                name.clone()
            } else {
                format!("{name} ({role})")
            }
        })
        .collect();
    push_field(&mut fields, "Contributors", contributors.join(", "));

    if let Some(contact) = &meta.contact {
        push_field(
            &mut fields,
            "Sources",
            contact.sources.clone().unwrap_or_default(),
        );
        push_field(
            &mut fields,
            "Homepage",
            contact.homepage.clone().unwrap_or_default(),
        );
    }

    vec![Block {
        kind: ModType::Quilt,
        title: meta.name.clone().unwrap_or_else(|| loader.id.clone()),
        fields,
        depends: quilt_depends(loader),
    }]
}

/// Quilt's `depends` and `breaks` lists as dependency rows.
fn quilt_depends(loader: &QuiltLoader) -> Vec<DepRow> {
    let mut rows: Vec<DepRow> = loader
        .depends
        .iter()
        .flat_map(|entry| {
            let alternatives = entry.is_group();

            entry.dependencies().iter().map(move |d| DepRow {
                name: d.id().to_owned(),
                version: d.versions().map_or_else(String::new, QuiltVersions::join),
                kind: Some(if alternatives || d.optional() || d.unless().is_some() {
                    DepKind::Optional
                } else {
                    DepKind::Required
                }),
                load_order: None,
                side: None,
            })
        })
        .collect();

    rows.extend(
        loader
            .breaks
            .iter()
            .flat_map(QuiltDepEntry::dependencies)
            .map(|d| DepRow {
                name: d.id().to_owned(),
                version: d.versions().map_or_else(String::new, QuiltVersions::join),
                kind: Some(DepKind::Incompatible),
                load_order: None,
                side: None,
            }),
    );

    rows
}
