//! `modcrawl mixins` — the mixin/target table and cross-JAR overlap report.

use anstyle::Style;

use super::labels::{mixin_tail, short_jar};
use super::lines::{file_header_lines, file_separator_lines, no_results};
use super::page::{Page, Section, render_table};
use super::style::{PURPLE, ROSE, bold, dim, fg, muted, paint};
use super::table::{cell, styled_cell, styled_right_cell};
use super::text;
use crate::core::classfile::{MixinConflict, MixinEntry, MixinOverlap, MixinPairOverlap};

/// One JAR's mixins, in input order.
pub(crate) struct JarMixins {
    pub label: String,
    pub mixins: Vec<MixinEntry>,
}

/// Render the mixins declared in each JAR and the classes they target.
pub(crate) fn render(jars: &[JarMixins], multi: bool, page: &Page) {
    let mut sections = Vec::new();

    for jar in jars {
        if jar.mixins.is_empty() {
            continue;
        }

        let separator = if multi {
            file_separator_lines()
        } else {
            Vec::new()
        };
        let count = text::count_label(jar.mixins.len(), "mixin", "mixins");
        let mut header = Vec::new();

        if multi {
            header.extend(file_header_lines(&jar.label));
            header.push(format!(
                "{}  {}",
                paint(bold(PURPLE), "MIXINS"),
                paint(muted(), &count)
            ));
        } else {
            header.push(format!(
                "{}  {}  {}  {}",
                paint(bold(PURPLE), "MIXINS"),
                paint(fg(), short_jar(&jar.label)),
                paint(dim(), "·"),
                paint(muted(), &count)
            ));
        }

        header.push(String::new());

        let rows = jar
            .mixins
            .iter()
            .map(|mixin| {
                vec![
                    cell(mixin_tail(&mixin.mixin_class)),
                    styled_cell(muted(), &mixin.target),
                ]
            })
            .collect();

        sections.push(Section {
            separator,
            header,
            rows,
            footer: Vec::new(),
        });
    }

    if sections.is_empty() {
        return;
    }

    render_table(
        &["MIXIN", "TARGET"],
        false,
        &sections,
        page,
        "mixin",
        "mixins",
    );
}

/// Render targets that are mixed into by classes from more than one JAR.
pub(crate) fn render_overlaps(overlaps: &[MixinOverlap], page: &Page) {
    if overlaps.is_empty() {
        no_results("No overlapping mixin targets found.");
        return;
    }

    let rows = overlaps
        .iter()
        .flat_map(|overlap| {
            overlap.mixins.iter().map(|entry| {
                vec![
                    cell(&overlap.target),
                    styled_cell(dim(), &entry.jar),
                    styled_cell(muted(), mixin_tail(&entry.mixin_class)),
                ]
            })
        })
        .collect();

    let section = Section {
        separator: Vec::new(),
        header: heading("OVERLAPPING MIXIN TARGETS", bold(ROSE)),
        rows,
        footer: Vec::new(),
    };

    render_table(
        &["TARGET", "JAR", "MIXIN"],
        true,
        &[section],
        page,
        "row",
        "rows",
    );
}

/// Render overlapping targets grouped by JAR pair.
pub(crate) fn render_mixin_pairs(pairs: &[MixinPairOverlap], page: &Page) {
    if pairs.is_empty() {
        no_results("No overlapping mixin pairs found.");
        return;
    }

    let rows = pairs
        .iter()
        .map(|pair| {
            vec![
                cell(&pair.jar_a),
                cell(&pair.jar_b),
                styled_right_cell(dim(), &pair.shared_targets.len().to_string()),
            ]
        })
        .collect();

    let section = Section {
        separator: Vec::new(),
        header: heading("OVERLAPPING MIXIN PAIRS", bold(ROSE)),
        rows,
        footer: Vec::new(),
    };

    render_table(
        &["JAR A", "JAR B", "SHARED"],
        true,
        &[section],
        page,
        "pair",
        "pairs",
    );
}

/// Render method-level injections that land on the same target method.
pub(crate) fn render_mixin_conflicts(conflicts: &[MixinConflict], page: &Page) {
    if conflicts.is_empty() {
        no_results("No method-level mixin conflicts found.");
        return;
    }

    let rows = conflicts
        .iter()
        .flat_map(|conflict| {
            conflict.injections.iter().map(|injection| {
                vec![
                    cell(&conflict.target),
                    cell(&conflict.method),
                    styled_cell(dim(), &injection.jar),
                    styled_cell(muted(), mixin_tail(&injection.mixin_class)),
                    cell(&injection.annotation),
                    styled_cell(dim(), injection.at.as_deref().unwrap_or("-")),
                ]
            })
        })
        .collect();

    let section = Section {
        separator: Vec::new(),
        header: heading("METHOD-LEVEL MIXIN CONFLICTS", bold(ROSE)),
        rows,
        footer: Vec::new(),
    };

    render_table(
        &["TARGET", "METHOD", "JAR", "MIXIN", "ANNOTATION", "AT"],
        true,
        &[section],
        page,
        "row",
        "rows",
    );
}

/// A report title followed by the blank line that separates it from the table.
fn heading(title: &str, style: Style) -> Vec<String> {
    vec![paint(style, title), String::new()]
}
