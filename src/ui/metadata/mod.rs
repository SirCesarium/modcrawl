//! `modcrawl metadata` — the grouped mod information blocks.

use anstream::println;
use anstyle::Style;

use super::style::{
    PURPLE, bold, dim, fg, kind_label, kind_style, link, loader_style, muted, paint, side_style,
};
use super::text;
use crate::core::dep::types::{DepKind, LoadOrder};
use crate::core::detect_mod_type::{ForgeModFormat, ModType};
use crate::core::metadata::ModMetadata;
use crate::core::side::Side;
use serde_json::Value;

mod forge;
mod json;
mod plugins;
mod velocity;

/// A single labeled field row.
struct Field(&'static str, String);

/// One row of the depends table. `kind`, `load_order`, and `side` are optional;
/// only `mods.toml` records a side.
struct DepRow {
    name: String,
    version: String,
    kind: Option<DepKind>,
    load_order: Option<LoadOrder>,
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
    let mut blocks = match meta {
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

    for block in &mut blocks {
        sanitize_block(block);
    }

    for (i, block) in blocks.iter().enumerate() {
        if i > 0 {
            println!();
        }

        print_block(block);
    }
}

/// Replace terminal control characters in every archive-provided string before
/// the renderer measures column widths.
fn sanitize_block(block: &mut Block) {
    block.title = text::sanitize(&block.title).into_owned();

    for Field(_, value) in &mut block.fields {
        *value = text::sanitize(value).into_owned();
    }

    for dep in &mut block.depends {
        dep.name = text::sanitize(&dep.name).into_owned();
        dep.version = text::sanitize(&dep.version).into_owned();

        if let Some(side) = &mut dep.side {
            *side = text::sanitize(side).into_owned();
        }
    }
}

/// Print the header, then the project, link, and dependency groups.
fn print_block(block: &Block) {
    let (side, side_source) = side_of(block);

    print_header(block);

    let project: Vec<&Field> = block
        .fields
        .iter()
        .filter(|Field(label, _)| !is_header_field(label, side_source))
        .filter(|Field(label, _)| !is_link_label(label))
        .filter(|Field(label, _)| *label != "Loader")
        .collect();
    let links: Vec<&Field> = block
        .fields
        .iter()
        .filter(|Field(label, _)| !is_header_field(label, side_source))
        .filter(|Field(label, _)| is_link_label(label))
        .collect();

    print_group("PROJECT", None);
    print_project(block, side.as_deref(), &project);

    if !links.is_empty() {
        print_group("LINKS", None);
        print_fields(&links, link());
    }

    if !block.depends.is_empty() {
        print_depends(&block.depends);
    }
}

/// The project group: loader and side first, then the declared fields, all
/// sharing one label column.
fn print_project(block: &Block, side: Option<&str>, fields: &[&Field]) {
    let mut label_width = fields
        .iter()
        .map(|Field(label, _)| text::width(&label.to_uppercase()))
        .max()
        .unwrap_or(0)
        .max(text::width("LOADER"));

    if side.is_some() {
        label_width = label_width.max(text::width("SIDE"));
    }

    print_row(
        "Loader",
        block.kind.label(),
        label_width,
        loader_style(&block.kind),
    );

    if let Some(side) = side {
        print_row("Side", side, label_width, side_style_of(side));
    }

    for field in fields {
        print_field(field, label_width, fg());
    }
}

/// A bold section title indented to align with the rows below it.
fn print_group(title: &str, detail: Option<&str>) {
    let mut line = paint(bold(PURPLE), title);

    if let Some(detail) = detail {
        line.push_str("  ");
        line.push_str(&paint(muted(), detail));
    }

    println!();
    println!("  {line}");
}

/// The side and the field it came from, if the metadata declares one.
fn side_of(block: &Block) -> (Option<String>, Option<&'static str>) {
    let environment = field_value(&block.fields, "Environment");
    let client_only = field_value(&block.fields, "Client side only");

    if let Some(environment) = environment {
        (Some(normalize_side(environment)), Some("Environment"))
    } else if client_only == Some("true") {
        (Some(String::from("client")), Some("Client side only"))
    } else {
        (None, None)
    }
}

/// Mod name and version.
fn print_header(block: &Block) {
    let name = if block.title.is_empty() {
        block.kind.label()
    } else {
        &block.title
    };
    let mut first = paint(Style::new().bold(), name);

    if let Some(version) = field_value(&block.fields, "Version") {
        first.push_str("  ");
        first.push_str(&paint(dim(), version));
    }

    println!("  {first}");
}

/// Whether a field moved into the header line.
fn is_header_field(label: &str, side_source: Option<&str>) -> bool {
    label == "Version" || Some(label) == side_source
}

/// Contact links get their own group and an underline.
fn is_link_label(label: &str) -> bool {
    matches!(
        label,
        "Sources"
            | "Homepage"
            | "Display URL"
            | "Source URL"
            | "Issue Tracker"
            | "Website"
            | "Update URL"
            | "Donation"
    )
}

/// The first non-empty value stored under `label`.
fn field_value<'a>(fields: &'a [Field], label: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|Field(field, value)| *field == label && !value.is_empty())
        .map(|Field(_, value)| value.as_str())
}

/// `*` is Fabric's spelling of "both sides".
fn normalize_side(value: &str) -> String {
    if value == "*" {
        String::from("both")
    } else {
        value.to_owned()
    }
}

/// Style for a side label, falling back to secondary text.
fn side_style_of(value: &str) -> Style {
    match value {
        "client" => side_style(Side::Client),
        "server" => side_style(Side::Server),
        "both" => side_style(Side::Both),
        _ => muted(),
    }
}

/// Print a group of aligned label/value rows, wrapping long values under the
/// value column.
fn print_fields(fields: &[&Field], value_style: Style) {
    let label_width = fields
        .iter()
        .map(|Field(label, _)| text::width(&label.to_uppercase()))
        .max()
        .unwrap_or(0);

    for field in fields {
        print_field(field, label_width, value_style);
    }
}

/// One label/value row with a hanging indent for wrapped values.
fn print_field(field: &Field, label_width: usize, value_style: Style) {
    let Field(label, value) = field;

    print_row(label, value, label_width, value_style);
}

/// One label/value row; `label` is uppercased and padded to `label_width`.
fn print_row(label: &str, value: &str, label_width: usize, value_style: Style) {
    const GAP: usize = 2;

    let label = text::pad(&label.to_uppercase(), label_width);
    let lines = match text::terminal_width() {
        Some(columns) => text::wrap(value, columns.saturating_sub(label_width + GAP + 4).max(24)),
        None => vec![value.to_owned()],
    };

    for (index, line) in lines.iter().enumerate() {
        if index == 0 {
            println!("    {}  {}", paint(dim(), &label), paint(value_style, line));
        } else {
            println!(
                "    {}  {}",
                " ".repeat(label_width),
                paint(value_style, line)
            );
        }
    }
}

/// Print the dependency group as compact indented rows. The kind comes first so
/// required and optional dependencies are distinct at a glance.
fn print_depends(depends: &[DepRow]) {
    print_group("DEPENDENCIES", None);

    let kind_width = depends
        .iter()
        .filter_map(|dep| dep.kind)
        .map(|kind| text::width(kind_label(kind)))
        .max()
        .unwrap_or(0);
    let name_width = depends
        .iter()
        .map(|dep| text::width(&dep.name))
        .max()
        .unwrap_or(0);
    let version_width = depends
        .iter()
        .map(|dep| text::width(&dep.version))
        .max()
        .unwrap_or(0);
    let show_order = depends.iter().any(|dep| dep.load_order.is_some());
    let show_side = depends.iter().any(|dep| dep.side.is_some());

    for dep in depends {
        let mut line = String::from("    ");

        if kind_width > 0 {
            let (label, style) = match dep.kind {
                Some(kind) => (kind_label(kind), kind_style(kind)),
                None => ("unknown", dim()),
            };

            line.push_str(&paint(style, &text::pad(label, kind_width)));
            line.push_str("  ");
        }

        line.push_str(&paint(fg(), &text::pad(&dep.name, name_width)));
        line.push_str("  ");

        if show_order || show_side {
            line.push_str(&paint(dim(), &text::pad(&dep.version, version_width)));
        } else {
            line.push_str(&paint(dim(), &dep.version));
        }

        if show_order {
            let order = dep.load_order.map_or("", LoadOrder::label);

            line.push_str("  ");
            line.push_str(&paint(dim(), &text::pad(order, 6)));
        }

        if show_side {
            let side = dep.side.as_deref().unwrap_or("both");

            line.push_str("  ");
            line.push_str(&paint(dim(), side));
        }

        println!("{line}");
    }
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
