//! `modcrawl metadata` — the key/value mod information table.

use anstream::println;

use super::style::{dim, kind_label, kind_style, loader_style, paint};
use super::table::{Cell, cell, print_table, styled_cell};
use crate::core::dep::types::DepKind;
use crate::core::detect_mod_type::{ForgeModFormat, ModType};
use crate::core::metadata::ModMetadata;
use serde_json::Value;

mod forge;
mod json;
mod plugins;
mod velocity;

/// A single labeled field row.
struct Field(&'static str, String);

/// One row of the depends table. `kind` and `side` are optional; only
/// `mods.toml` records a side.
struct DepRow {
    name: String,
    version: String,
    kind: Option<DepKind>,
    side: Option<String>,
}

/// Everything one loader's metadata renders as.
struct Block {
    kind: ModType,
    title: String,
    fields: Vec<Field>,
    depends: Vec<DepRow>,
}

/// Render one JAR's metadata. `mods.toml` and `mcmod.info` can declare several
/// entries in one file; each becomes its own block.
pub(crate) fn render(meta: &ModMetadata) {
    let blocks = match meta {
        ModMetadata::Fabric(m) => json::fabric(m),
        ModMetadata::Quilt(m) => json::quilt(m),
        ModMetadata::ForgeLegacy(entries) => forge::forge_legacy(entries),
        ModMetadata::Forge(m) => forge::forge(m, ModType::Forge(ForgeModFormat::ModsToml)),
        ModMetadata::NeoForge(m) => forge::forge(m, ModType::NeoForge),
        ModMetadata::Bukkit(m) => plugins::bukkit(m),
        ModMetadata::Bungee(m) => plugins::bungee(m),
        ModMetadata::Paper(m) => plugins::paper(m),
        ModMetadata::Velocity(m) => velocity::velocity(m),
    };

    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            println!();
        }
        print_block(block);
    }
}

/// Print the header, field table, and optional depends table for a block.
fn print_block(block: &Block) {
    let name = block.kind.label();
    let title = if block.title.is_empty() {
        name.to_owned()
    } else {
        format!("{} {}", name, block.title)
    };

    println!("{}", paint(loader_style(&block.kind), &title));
    println!();

    if !block.fields.is_empty() {
        let rows: Vec<_> = block
            .fields
            .iter()
            .map(|Field(label, value)| vec![styled_cell(dim(), label), cell(value)])
            .collect();

        print_table(&["FIELD", "VALUE"], &rows);
    }

    if !block.depends.is_empty() {
        println!();
        print_depends(&block.depends);
    }
}

/// Print the depends table, adding KIND and SIDE only when some row has them.
fn print_depends(depends: &[DepRow]) {
    let show_kind = depends.iter().any(|d| d.kind.is_some());
    let show_side = depends.iter().any(|d| d.side.is_some());

    let mut headers = vec!["DEPENDS", "VERSION"];
    if show_kind {
        headers.push("KIND");
    }
    if show_side {
        headers.push("SIDE");
    }

    let rows: Vec<Vec<Cell>> = depends
        .iter()
        .map(|dep| {
            let mut row = vec![cell(&dep.name), styled_cell(dim(), &dep.version)];

            if show_kind {
                row.push(match dep.kind {
                    Some(k) => styled_cell(kind_style(k), kind_label(k)),
                    None => cell(""),
                });
            }

            if show_side {
                row.push(styled_cell(dim(), dep.side.as_deref().unwrap_or("both")));
            }

            row
        })
        .collect();

    print_table(&headers, &rows);
}

/// Append `(label, value)` only when the value is non-empty.
fn push_field(fields: &mut Vec<Field>, label: &'static str, value: String) {
    if !value.is_empty() {
        fields.push(Field(label, value));
    }
}

/// Join authors into a single comma-separated line.
fn join_authors(authors: &[String]) -> String {
    authors.join(", ")
}

/// Flatten a serde `Value` into a version-range string.
fn version_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" or "),
        _ => String::new(),
    }
}
