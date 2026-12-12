//! `modcrawl dupes` — the duplicate-class tables.

use anstyle::Style;

use super::lines::no_results;
use super::page::{Page, Section, render_table};
use super::style::{AMBER, RED, bold, dim, muted, paint};
use super::table::{Cell, cell, styled_cell, styled_right_cell};
use super::text;
use crate::core::classfile::{ConflictEntry, DupEntry, group_conflicts};

/// Render duplicates, grouped by file pair or by class.
///
/// By default only pairs whose bytes differ are shown; `all` includes the
/// byte-identical copies, which rarely need attention.
pub(crate) fn render(entries: &[DupEntry], by_class: bool, all: bool, page: &Page) {
    if entries.is_empty() {
        no_results("No duplicate classes found.");
        return;
    }

    if by_class {
        render_by_class(entries, all, page);
    } else {
        render_pairs(entries, all, page);
    }
}

/// `CLASS / FILES / CONTENT` — one row per duplicated class.
fn render_by_class(entries: &[DupEntry], all: bool, page: &Page) {
    let shown: Vec<&DupEntry> = entries
        .iter()
        .filter(|entry| all || entry.differs)
        .collect();

    if shown.is_empty() {
        print_hidden(entries);
        return;
    }

    let differing = entries.iter().filter(|entry| entry.differs).count();
    let detail = format!(
        "{}  ·  {differing} differ",
        text::count_label(entries.len(), "class", "classes")
    );

    let rows = shown
        .iter()
        .map(|entry| {
            vec![
                cell(&entry.class_name),
                styled_cell(dim(), &entry.files.join(", ")),
                state_cell(entry.differs),
            ]
        })
        .collect();

    let section = Section {
        separator: Vec::new(),
        header: vec![title(&detail), String::new()],
        rows,
        footer: Vec::new(),
    };

    render_table(
        &["CLASS", "FILES", "CONTENT"],
        false,
        &[section],
        page,
        "class",
        "classes",
    );
}

/// `FILE A / FILE B / STATE / SHARED / DIFFER` — one row per pair, worst first.
fn render_pairs(entries: &[DupEntry], all: bool, page: &Page) {
    let mut pairs: Vec<ConflictEntry> = group_conflicts(entries)
        .into_iter()
        .filter(|pair| all || pair.differing_classes > 0)
        .collect();

    if pairs.is_empty() {
        print_hidden(entries);
        return;
    }

    pairs.sort_by(|a, b| {
        b.differing_classes
            .cmp(&a.differing_classes)
            .then_with(|| b.classes.len().cmp(&a.classes.len()))
            .then_with(|| a.file_a.cmp(&b.file_a))
            .then_with(|| a.file_b.cmp(&b.file_b))
    });

    let shared: usize = pairs.iter().map(|pair| pair.classes.len()).sum();
    let differing: usize = pairs.iter().map(|pair| pair.differing_classes).sum();
    let detail = format!(
        "{}  ·  {shared} shared  ·  {differing} differ",
        text::count_label(pairs.len(), "pair", "pairs")
    );

    let rows = pairs
        .iter()
        .map(|pair| {
            vec![
                cell(&pair.file_a),
                cell(&pair.file_b),
                state_cell(pair.differing_classes > 0),
                styled_right_cell(muted(), &pair.classes.len().to_string()),
                styled_right_cell(
                    differ_style(pair.differing_classes),
                    &pair.differing_classes.to_string(),
                ),
            ]
        })
        .collect();

    let note = if all {
        "IDENTICAL rows store the same bytes; they cannot conflict at runtime."
    } else {
        "Byte-identical pairs stay hidden until --all."
    };

    let section = Section {
        separator: Vec::new(),
        header: vec![title(&detail), String::new()],
        rows,
        footer: vec![String::new(), paint(dim(), note)],
    };

    render_table(
        &["FILE A", "FILE B", "STATE", "SHARED", "DIFFER"],
        false,
        &[section],
        page,
        "pair",
        "pairs",
    );
}

/// The report title with its counts.
fn title(detail: &str) -> String {
    format!(
        "{}  {}",
        paint(bold(AMBER), "DUPLICATE CLASSES"),
        paint(muted(), detail)
    )
}

/// Note that only byte-identical copies exist.
fn print_hidden(entries: &[DupEntry]) {
    no_results(&format!(
        "No divergent copies: all {} duplicate classes are byte-identical (use --all to list them).",
        entries.len()
    ));
}

/// `CONFLICT` in red, `IDENTICAL` in secondary text.
fn state_cell(differs: bool) -> Cell {
    if differs {
        styled_cell(Style::new().fg_color(Some(RED)), "CONFLICT")
    } else {
        styled_cell(muted(), "IDENTICAL")
    }
}

/// A nonzero difference count is a conflict, so it matches the state color.
fn differ_style(count: usize) -> Style {
    if count == 0 {
        muted()
    } else {
        Style::new().fg_color(Some(RED))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflicts_never_pair_a_file_with_itself() {
        let entry = DupEntry {
            class_name: String::from("com/example/Shared.class"),
            files: vec![String::from("foo.jar"), String::from("foo.jar")],
            differs: false,
            fingerprints: Vec::new(),
        };

        assert!(group_conflicts(&[entry]).is_empty());
    }
}
