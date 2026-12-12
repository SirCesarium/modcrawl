//! `modcrawl classes` — the class listing table.

use std::collections::BTreeSet;

use super::lines::{file_header_lines, file_separator_lines};
use super::page::{Page, Section, render_table};
use super::style::{PURPLE, bold, dim, muted, paint};
use super::table::{cell, styled_right_cell};
use crate::core::classfile::ClassEntry;

/// One JAR's filtered classes and its unfiltered class count.
pub(crate) struct JarClasses {
    pub label: String,
    pub classes: Vec<ClassEntry>,
    pub total: usize,
}

/// Render the list of classes found in a JAR, split into pages.
pub(crate) fn render(jars: &[JarClasses], multi: bool, page: &Page) {
    let sections: Vec<Section> = jars
        .iter()
        .filter(|jar| !jar.classes.is_empty())
        .map(|jar| section(jar, multi))
        .collect();

    if sections.is_empty() {
        return;
    }

    render_table(
        &["CLASS", "JAVA", "ACCESS"],
        true,
        &sections,
        page,
        "class",
        "classes",
    );
}

/// One JAR's banner, summary, and rows; a page that starts inside the JAR
/// repeats the banner and summary.
fn section(jar: &JarClasses, multi: bool) -> Section {
    let mut header = Vec::new();

    if multi {
        header.extend(file_header_lines(&jar.label));
    }

    header.push(summary(&jar.classes, jar.total));

    let rows = jar
        .classes
        .iter()
        .map(|class| {
            vec![
                cell(&class.name),
                styled_right_cell(dim(), &class.java_version),
                cell(&class.access_flags.join(" ")),
            ]
        })
        .collect();

    Section {
        separator: file_separator_lines(),
        header,
        rows,
        footer: Vec::new(),
    }
}

/// `CLASSES  224  ·  Java 21`, or `CLASSES  112 of 3669  ·  Java 17` when a
/// filter hides some classes.
fn summary(classes: &[ClassEntry], total: usize) -> String {
    let versions: BTreeSet<&str> = classes
        .iter()
        .map(|entry| entry.java_version.as_str())
        .collect();
    let mut versions: Vec<&str> = versions.into_iter().collect();

    versions.sort_by_key(|version| {
        version
            .trim_end_matches('+')
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });

    let count = if classes.len() < total {
        format!("{} of {total}", classes.len())
    } else {
        classes.len().to_string()
    };
    let detail = format!("{count}  ·  Java {}", versions.join(", "));

    format!(
        "{}  {}",
        paint(bold(PURPLE), "CLASSES"),
        paint(muted(), &detail)
    )
}
