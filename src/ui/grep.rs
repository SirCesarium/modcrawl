//! `modcrawl grep` — constant-pool matches as a flat table.

use anstream::println;

use super::labels::short_class;
use super::lines::{file_header_lines, file_separator_lines};
use super::page::{Page, Section, render_table};
use super::style::{PURPLE, bold, dim, muted, paint};
use super::table::{cell, styled_cell};
use super::text;
use crate::core::classfile::GrepMatch;

/// One JAR's filtered constant-pool matches, plus the matches hidden by
/// `--limit`.
pub(crate) struct JarMatches {
    pub label: String,
    pub matches: Vec<GrepMatch>,
    pub hidden: usize,
}

/// Render the constant-pool entries matching the needle: one row per match.
pub(crate) fn render(jars: &[JarMatches], multi: bool, page: &Page) {
    let sections: Vec<Section> = jars.iter().map(|jar| section(jar, multi)).collect();

    if sections.is_empty() {
        return;
    }

    // `--limit 0` leaves sections with a heading and a hidden note but no
    // rows; the table renderer skips them, so print the notes directly.
    if sections.iter().all(|section| section.rows.is_empty()) {
        let mut printed = false;

        for section in &sections {
            if printed {
                for line in &section.separator {
                    println!("{line}");
                }
            }

            for line in &section.header {
                println!("{line}");
            }

            if let Some(note) = section.footer.iter().find(|line| !line.is_empty()) {
                println!("{note}");
            }

            printed = true;
        }

        return;
    }

    render_table(
        &["CLASS", "TAG", "VALUE"],
        false,
        &sections,
        page,
        "match",
        "matches",
    );
}

/// One JAR's banner, match count, and rows.
fn section(jar: &JarMatches, multi: bool) -> Section {
    let mut header = Vec::new();

    if multi {
        header.extend(file_header_lines(&jar.label));
    }

    header.push(format!(
        "{}  {}",
        paint(bold(PURPLE), "CONSTANT POOL"),
        paint(
            muted(),
            &text::count_label(jar.matches.len() + jar.hidden, "match", "matches")
        )
    ));
    header.push(String::new());

    let rows = jar
        .matches
        .iter()
        .map(|m| {
            vec![
                styled_cell(muted(), &short_class(&m.class_file)),
                styled_cell(dim(), &m.pool_tag),
                cell(&m.value),
            ]
        })
        .collect();

    let footer = if jar.hidden > 0 {
        vec![String::new(), hidden_note(jar.hidden)]
    } else {
        Vec::new()
    };

    Section {
        separator: file_separator_lines(),
        header,
        rows,
        footer,
    }
}

/// Note that `--quiet` stopped before the last match in a JAR.
pub(crate) fn more_matches(count: usize) {
    println!();
    println!("{}", hidden_note(count));
}

/// Muted line that reports matches hidden by `--limit`.
fn hidden_note(count: usize) -> String {
    paint(
        dim(),
        &format!(
            "… {} hidden (raise --limit or use --json)",
            text::count_label(count, "match", "matches")
        ),
    )
}
