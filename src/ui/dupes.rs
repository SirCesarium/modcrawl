//! `modcrawl dupes` — the duplicate-class tables.

use anstream::println;
use anstyle::Style;

use super::lines::no_results;
use super::style::{dim, paint};
use super::table::{cell, print_table, styled_cell};
use crate::core::classfile::{DupEntry, group_conflicts};

/// How many class names to show as an example for one conflicting pair.
const EXAMPLES: usize = 3;

/// Render duplicates, grouped by class or by file pair.
///
/// By default only classes whose bytes differ are shown; `all` includes the
/// byte-identical copies, which rarely need attention.
pub(crate) fn render(entries: &[DupEntry], by_class: bool, all: bool) {
    if entries.is_empty() {
        no_results("No duplicate classes found.");
        return;
    }

    let differing = entries.iter().filter(|entry| entry.differs).count();

    if differing == 0 && !all {
        no_results(&format!(
            "No divergent copies: all {} duplicate classes are byte-identical (use --all to list them).",
            entries.len()
        ));
        return;
    }

    if by_class {
        render_by_class(entries, all);
    } else {
        render_pairs(entries, all);
    }
}

/// Summary line shared by both views.
fn summary(all: &[DupEntry]) -> String {
    let differing = all.iter().filter(|entry| entry.differs).count();

    format!(
        "Classes with different bytes: {differing} of {}.",
        all.len()
    )
}

/// `CLASS / FILES` — one row per duplicated class.
fn render_by_class(entries: &[DupEntry], all: bool) {
    println!("{}", paint(Style::new().bold(), "Duplicate classes"));
    println!();
    println!("{}", paint(dim(), &summary(entries)));
    println!();

    let rows: Vec<_> = entries
        .iter()
        .filter(|entry| all || entry.differs)
        .map(|d| {
            vec![
                cell(&d.class_name),
                styled_cell(dim(), &d.files.join(", ")),
                cell(if d.differs { "differs" } else { "identical" }),
            ]
        })
        .collect();

    print_table(&["CLASS", "FILES", "CONTENT"], &rows);
}

/// `FILES / SHARED / DIFFER` — one row per pair of JARs that share classes.
fn render_pairs(entries: &[DupEntry], all: bool) {
    let pairs: Vec<_> = group_conflicts(entries)
        .into_iter()
        .filter(|pair| all || pair.differing_classes > 0)
        .collect();

    if pairs.is_empty() {
        no_results("No duplicate classes found.");
        return;
    }

    println!(
        "{}",
        paint(Style::new().bold(), "Shared classes by file pair")
    );
    println!();
    println!("{}", paint(dim(), &summary(entries)));
    println!();

    let rows: Vec<_> = pairs
        .iter()
        .map(|e| {
            vec![
                cell(&format!("{}  <->  {}", e.file_a, e.file_b)),
                cell(&e.classes.len().to_string()),
                cell(&e.differing_classes.to_string()),
                styled_cell(dim(), &examples(&e.classes)),
            ]
        })
        .collect();

    print_table(&["FILES", "SHARED", "DIFFER", "E.G."], &rows);
}

/// First few class names, so a pair with hundreds of hits stays readable.
fn examples(classes: &[String]) -> String {
    let mut shown: Vec<&str> = classes.iter().take(EXAMPLES).map(String::as_str).collect();

    if classes.len() > EXAMPLES {
        shown.push("...");
    }

    shown.join(", ")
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

    #[test]
    fn examples_are_capped() {
        let classes: Vec<String> = (0..5).map(|i| format!("C{i}.class")).collect();

        assert_eq!(examples(&classes), "C0.class, C1.class, C2.class, ...");
    }
}
