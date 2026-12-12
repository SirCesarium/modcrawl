//! `modcrawl loader` — the loader detection line and grouped listing.

use anstream::println;

use super::labels::path_label_lines;
use super::style::{PURPLE, bold, loader_color, loader_style, muted, paint};
use super::table::{cell, group_label, print_plain_table, styled_cell};
use super::text;
use crate::core::detect_mod_type::ModType;

/// Render a single detected type on its own line, colored by loader.
pub(crate) fn render(kind: &ModType) {
    println!("{}", paint(loader_style(kind), kind.label()));
}

/// One detected type from a concatenated stream, tagged with its position.
pub(crate) fn render_tagged(index: usize, kind: &ModType) {
    println!("[{index}] {}", paint(loader_style(kind), kind.label()));
}

/// Render many detected types grouped by loader, or as one flat table with
/// `flat`.
pub(crate) fn render_multi(entries: &[(String, ModType)], flat: bool) {
    if flat {
        render_flat(entries);
    } else {
        render_grouped(entries);
    }
}

/// `LOADERS  N files` followed by one `TYPE / FILE` row per JAR.
fn render_flat(entries: &[(String, ModType)]) {
    println!(
        "{}  {}",
        paint(bold(PURPLE), "LOADERS"),
        paint(muted(), &text::count_label(entries.len(), "file", "files"))
    );
    println!();

    let rows: Vec<_> = entries
        .iter()
        .map(|(file, kind)| vec![styled_cell(loader_style(kind), kind.label()), cell(file)])
        .collect();

    print_plain_table(&["TYPE", "FILE"], &rows);
}

/// One section per loader, titled in that loader's color.
fn render_grouped(entries: &[(String, ModType)]) {
    println!(
        "{}  {}",
        paint(bold(PURPLE), "LOADERS"),
        paint(muted(), "grouped by type")
    );

    for kind in distinct_types(entries) {
        group_label(kind.label(), None, loader_color(kind));

        let width = text::terminal_width().map(|columns| columns.saturating_sub(2));

        for (file, entry_kind) in entries {
            if entry_kind == kind {
                for (index, line) in path_label_lines(file, width).iter().enumerate() {
                    let indent = if index == 0 { "" } else { "  " };

                    println!("{indent}{line}");
                }
            }
        }
    }
}

/// Loader types in the order they first appear.
fn distinct_types(entries: &[(String, ModType)]) -> Vec<&ModType> {
    let mut types = Vec::new();

    for (_, kind) in entries {
        if !types.contains(&kind) {
            types.push(kind);
        }
    }

    types
}
