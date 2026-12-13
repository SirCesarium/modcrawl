//! Velocity plugin metadata rendered from JSON.

use crate::core::dep::types::DepKind;
use crate::core::detect_mod_type::{ModType, PluginType};
use crate::core::loaders::velocity::metadata::VelocityPluginMetadata;

use super::{Block, DepRow, join_authors, push_field};

/// Velocity's `velocity-plugin.json`.
pub(super) fn velocity(m: &VelocityPluginMetadata) -> Vec<Block> {
    let mut fields = Vec::new();

    push_field(&mut fields, "ID", m.id.clone());
    push_field(&mut fields, "Name", m.name.clone().unwrap_or_default());
    push_field(
        &mut fields,
        "Version",
        m.version.clone().unwrap_or_default(),
    );
    push_field(&mut fields, "Main", m.main.clone().unwrap_or_default());
    push_field(
        &mut fields,
        "Description",
        m.description.clone().unwrap_or_default(),
    );
    push_field(&mut fields, "Authors", join_authors(&m.authors));
    push_field(&mut fields, "Provides", m.provides.join(", "));

    let depends = m
        .dependencies
        .iter()
        .map(|d| DepRow {
            name: d.id.clone(),
            version: String::new(),
            kind: Some(if d.optional {
                DepKind::Optional
            } else {
                DepKind::Required
            }),
            load_order: None,
            side: None,
        })
        .collect();

    vec![Block {
        kind: ModType::Plugin(PluginType::Velocity),
        title: m.name.clone().unwrap_or_else(|| m.id.clone()),
        fields,
        depends,
    }]
}
