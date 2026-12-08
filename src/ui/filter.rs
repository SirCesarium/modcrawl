//! `modcrawl filter` — the file/type/side table.

use super::style::{loader_style, side_label, side_style};
use super::table::{cell, print_table, styled_cell};
use crate::core::detect_mod_type::ModType;
use crate::core::side::Side;

/// Render each matched JAR as a `FILE / TYPE / SIDE` row.
///
/// The `MATCH` column appears only when at least one row carries a reason,
/// which happens when the caller enabled a predicate beyond loader and side.
pub(crate) fn render(entries: &[(String, ModType, Side, Vec<String>)]) {
    let show_matches = entries.iter().any(|(_, _, _, reasons)| !reasons.is_empty());

    let rows: Vec<_> = entries
        .iter()
        .map(|(file, kind, side, reasons)| {
            let mut row = vec![
                cell(file),
                styled_cell(loader_style(kind), kind.label()),
                styled_cell(side_style(*side), side_label(*side)),
            ];

            if show_matches {
                row.push(cell(&reasons.join(", ")));
            }

            row
        })
        .collect();

    let mut headers = vec!["FILE", "TYPE", "SIDE"];
    if show_matches {
        headers.push("MATCH");
    }

    print_table(&headers, &rows);
}
