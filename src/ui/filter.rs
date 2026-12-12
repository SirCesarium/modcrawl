//! `modcrawl filter` — the matched files table.

use anstream::println;
use anstyle::Style;

use super::style::{PURPLE, RED, bold, dim, loader_style, muted, paint, side_label, side_style};
use super::table::{Cell, cell, print_plain_table, styled_cell};
use super::text;
use crate::core::detect_mod_type::ModType;
use crate::core::side::Side;

/// A matched file: path, loader, side, and the `(kind, value)` reasons.
type Matched = (String, ModType, Side, Vec<(String, String)>);

/// Render each matched JAR as a `FILE / TYPE / SIDE` row.
///
/// When a predicate recorded why a JAR matched, each `(kind, value)` reason
/// gets its own row and the file repeats, so the densest columns stay
/// scannable.
pub(crate) fn render(entries: &[Matched]) {
    let show_matches = entries.iter().any(|(_, _, _, reasons)| !reasons.is_empty());

    println!(
        "{}  {}",
        paint(bold(PURPLE), "MATCHED"),
        paint(muted(), &text::count_label(entries.len(), "file", "files"))
    );
    println!();

    let rows = if show_matches {
        reason_rows(entries)
    } else {
        entries
            .iter()
            .map(|(file, kind, side, _)| head_row(file, kind, *side))
            .collect()
    };

    let mut headers = vec!["FILE", "TYPE", "SIDE"];
    if show_matches {
        headers.extend(["KIND", "VALUE"]);
    }

    print_plain_table(&headers, &rows);
}

/// One row per reason, repeating the file columns.
fn reason_rows(entries: &[Matched]) -> Vec<Vec<Cell>> {
    let mut rows = Vec::new();

    for (file, kind, side, reasons) in entries {
        if reasons.is_empty() {
            rows.push(head_row(file, kind, *side));
            continue;
        }

        for (reason_kind, value) in reasons {
            let mut row = head_row(file, kind, *side);

            row.push(styled_cell(dim(), &reason_kind.replace('_', " ")));
            row.push(value_cell(reason_kind, value));

            rows.push(row);
        }
    }

    rows
}

/// The three columns shared by every row.
fn head_row(file: &str, kind: &ModType, side: Side) -> Vec<Cell> {
    vec![
        cell(file),
        styled_cell(loader_style(kind), kind.label()),
        styled_cell(side_style(side), side_label(side)),
    ]
}

/// A problem finding is red; every other reason is secondary text.
fn value_cell(reason_kind: &str, value: &str) -> Cell {
    if reason_kind == "missing_dep" || reason_kind == "incompatible" {
        styled_cell(Style::new().fg_color(Some(RED)), value)
    } else {
        styled_cell(muted(), value)
    }
}
