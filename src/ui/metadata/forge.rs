//! Forge, `NeoForge`, and legacy Forge metadata rendered from TOML or JSON.

use crate::core::dep::types::{DepKind, VersionRange};
use crate::core::detect_mod_type::{ForgeModFormat, ModType};
use crate::core::loaders::forge::dep::{forge_dep_kind, forge_load_order};
use crate::core::loaders::forge::metadata::{ModsTomlMetadata, ModsTomlMod};
use crate::core::loaders::forge_legacy::metadata::ForgeLegacyModEntry;

use super::{Block, DepRow, Field, push_field, version_string};

/// Forge/NeoForge `mods.toml`. File-level fields ride on the first block, each
/// `mods[]` entry gets its own, and the merged dependency table goes on the last.
pub(super) fn forge(m: &ModsTomlMetadata, kind: ModType) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut entries = m.mods.iter();

    if let Some(first) = entries.next() {
        let mut fields = Vec::new();

        push_field(&mut fields, "Loader", kind.label().to_owned());
        push_field(&mut fields, "Loader Version", loader_version(m, &kind));
        push_field(
            &mut fields,
            "License",
            m.license.clone().unwrap_or_default(),
        );
        push_field(
            &mut fields,
            "Display URL",
            m.display_url.clone().unwrap_or_default(),
        );
        push_client_side_only(&mut fields, m);

        push_mod_fields(&mut fields, first);

        blocks.push(Block {
            kind: kind.clone(),
            title: mod_title(first),
            fields,
            depends: Vec::new(),
        });
    }

    for entry in entries {
        let mut fields = Vec::new();
        push_mod_fields(&mut fields, entry);

        blocks.push(Block {
            kind: kind.clone(),
            title: mod_title(entry),
            fields,
            depends: Vec::new(),
        });
    }

    let depends = forge_depends(m);

    if let Some(last) = blocks.last_mut() {
        last.depends = depends;
    } else {
        let mut fields = Vec::new();

        push_field(&mut fields, "Loader", kind.label().to_owned());
        push_field(&mut fields, "Loader Version", loader_version(m, &kind));
        push_field(
            &mut fields,
            "License",
            m.license.clone().unwrap_or_default(),
        );
        push_field(
            &mut fields,
            "Display URL",
            m.display_url.clone().unwrap_or_default(),
        );
        push_client_side_only(&mut fields, m);

        blocks.push(Block {
            kind,
            title: String::new(),
            fields,
            depends,
        });
    }

    blocks
}

/// The loader's own version as a bare number: the lower bound of the `forge` or
/// `neoforge` dependency, falling back to `loaderVersion` verbatim.
fn loader_version(m: &ModsTomlMetadata, kind: &ModType) -> String {
    let loader_id = match kind {
        ModType::NeoForge => "neoforge",
        ModType::Forge(_) => "forge",
        _ => "",
    };

    let from_dep = m
        .dependencies
        .values()
        .flatten()
        .filter(|d| d.mod_id == loader_id)
        .filter_map(|d| d.version_range.clone())
        .find_map(|raw| VersionRange::parse(Some(raw)).min);

    from_dep.unwrap_or_else(|| m.loader_version.clone().unwrap_or_default())
}

/// Note `clientSideOnly` when the mod declares it.
fn push_client_side_only(fields: &mut Vec<Field>, m: &ModsTomlMetadata) {
    if let Some(client_only) = m.client_side_only {
        push_field(fields, "Client side only", client_only.to_string());
    }
}

/// The per-entry fields every `mods[]` block carries.
fn push_mod_fields(fields: &mut Vec<Field>, entry: &ModsTomlMod) {
    push_field(fields, "Mod ID", entry.mod_id.clone());
    push_field(fields, "Version", entry.version.clone().unwrap_or_default());
    push_field(
        fields,
        "Description",
        entry.description.clone().unwrap_or_default(),
    );

    let authors = entry
        .authors
        .as_ref()
        .map_or_else(String::new, version_string);
    push_field(fields, "Authors", authors);
}

/// A `mods[]` entry's display title: its name, falling back to the mod ID.
fn mod_title(entry: &ModsTomlMod) -> String {
    entry
        .display_name
        .clone()
        .unwrap_or_else(|| entry.mod_id.clone())
}

/// Forge/NeoForge `dependencies` map as rows. The only loader that records a
/// per-dependency side.
fn forge_depends(m: &ModsTomlMetadata) -> Vec<DepRow> {
    m.dependencies
        .values()
        .flat_map(|deps| {
            deps.iter().map(|d| {
                let kind = forge_dep_kind(d.dep_type.as_deref(), d.mandatory);

                DepRow {
                    name: d.mod_id.clone(),
                    version: d.version_range.clone().unwrap_or_default(),
                    kind: Some(kind),
                    load_order: forge_load_order(d.ordering.as_deref()),
                    side: d.side.as_ref().map(|s| s.to_lowercase()),
                }
            })
        })
        .collect()
}

/// Legacy Forge `mcmod.info`. The file is an array, so every entry is a block.
pub(super) fn forge_legacy(entries: &[ForgeLegacyModEntry]) -> Vec<Block> {
    entries
        .iter()
        .map(|entry| {
            let mut fields = Vec::new();

            push_field(&mut fields, "Mod ID", entry.modid.clone());
            push_field(&mut fields, "Name", entry.name.clone().unwrap_or_default());
            push_field(
                &mut fields,
                "Version",
                entry.version.clone().unwrap_or_default(),
            );

            push_field(
                &mut fields,
                "MC Version",
                entry.mcversion.clone().unwrap_or_default(),
            );

            push_field(
                &mut fields,
                "Description",
                entry.description.clone().unwrap_or_default(),
            );

            let authors = if entry.author_list.is_empty() {
                entry.authors.clone().join(", ")
            } else {
                entry.author_list.join(", ")
            };
            push_field(&mut fields, "Authors", authors);

            let title = entry.name.clone().unwrap_or_else(|| entry.modid.clone());

            Block {
                kind: ModType::Forge(ForgeModFormat::McmodInfo),
                title,
                fields,
                depends: legacy_depends(entry),
            }
        })
        .collect()
}

/// A legacy entry's `dependencies` list as rows. Records neither version nor
/// side.
fn legacy_depends(entry: &ForgeLegacyModEntry) -> Vec<DepRow> {
    entry
        .dependencies
        .iter()
        .map(|name| DepRow {
            name: name.clone(),
            version: String::new(),
            kind: Some(DepKind::Required),
            load_order: None,
            side: None,
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use toml::from_str;

    #[test]
    fn loader_version_prefers_the_loader_dependency() {
        let m: ModsTomlMetadata = from_str(
            r#"
loaderVersion = "[0,)"

[[mods]]
modId = "create"

[[dependencies.create]]
modId = "neoforge"
versionRange = "[21.1.219,)"
"#,
        )
        .expect("toml parses");

        let v = loader_version(&m, &ModType::NeoForge);
        assert_eq!(v, "21.1.219");
    }

    #[test]
    fn loader_version_uses_the_forge_dependency_for_forge() {
        let m: ModsTomlMetadata = from_str(
            r#"
loaderVersion = "[47,)"

[[mods]]
modId = "forgedemo"

[[dependencies.forgedemo]]
modId = "forge"
versionRange = "[47,)"
"#,
        )
        .expect("toml parses");

        assert_eq!(
            loader_version(&m, &ModType::Forge(ForgeModFormat::ModsToml)),
            "47"
        );
    }

    #[test]
    fn loader_version_falls_back_to_loader_version_field() {
        let m: ModsTomlMetadata = from_str(
            r#"
loaderVersion = "[4,)"

[[mods]]
modId = "nodep"
"#,
        )
        .expect("toml parses");

        assert_eq!(loader_version(&m, &ModType::NeoForge), "[4,)");
    }
}
