//! `modcrawl filter` — the file/type/side table.

use super::style::{loader_style, side_label, side_style};
use super::table::{cell, print_table, styled_cell};
use crate::core::detect_mod_type::ModType;
use crate::core::side::Side;

/// Render each matched JAR as a `FILE / TYPE / SIDE` row.
pub(crate) fn render(entries: &[(String, ModType, Side)]) {
    let rows: Vec<_> = entries
        .iter()
        .map(|(file, kind, side)| {
            vec![
                cell(file),
                styled_cell(loader_style(kind), kind.label()),
                styled_cell(side_style(*side), side_label(*side)),
            ]
        })
        .collect();

    print_table(&["FILE", "TYPE", "SIDE"], &rows);
}
