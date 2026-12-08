//! `modcrawl mixins` — the mixin/target table and cross-JAR overlap report.

use anstream::println;
use anstyle::Style;

use super::lines::no_results;
use super::style::{dim, paint};
use super::table::{cell, print_table, styled_cell};
use crate::core::classfile::{MixinConflict, MixinEntry, MixinOverlap, MixinPairOverlap};

/// Render the mixins declared in a JAR and the classes they target.
pub(crate) fn render(mixins: &[MixinEntry]) {
    if mixins.is_empty() {
        no_results("No mixins found.");
        return;
    }

    println!("{}", paint(Style::new().bold(), "Mixins"));
    println!();

    let rows: Vec<_> = mixins
        .iter()
        .map(|m| vec![cell(&m.mixin_class), styled_cell(dim(), &m.target)])
        .collect();

    print_table(&["MIXIN", "TARGET"], &rows);
}

/// Render targets that are mixed into by classes from more than one JAR.
pub(crate) fn render_overlaps(overlaps: &[MixinOverlap]) {
    if overlaps.is_empty() {
        no_results("No overlapping mixin targets found.");
        return;
    }

    println!(
        "{}",
        paint(Style::new().bold(), "Overlapping mixin targets")
    );
    println!();

    let rows: Vec<_> = overlaps
        .iter()
        .flat_map(|o| {
            o.mixins.iter().map(|e| {
                vec![
                    cell(&o.target),
                    styled_cell(dim(), &e.jar),
                    styled_cell(dim(), &e.mixin_class),
                ]
            })
        })
        .collect();

    print_table(&["TARGET", "JAR", "MIXIN"], &rows);
}

/// Render overlapping targets grouped by JAR pair.
pub(crate) fn render_mixin_pairs(pairs: &[MixinPairOverlap]) {
    if pairs.is_empty() {
        no_results("No overlapping mixin pairs found.");
        return;
    }

    println!("{}", paint(Style::new().bold(), "Overlapping mixin pairs"));
    println!();

    let rows: Vec<_> = pairs
        .iter()
        .map(|pair| {
            vec![
                cell(&pair.jar_a),
                cell(&pair.jar_b),
                styled_cell(dim(), &pair.shared_targets.len().to_string()),
            ]
        })
        .collect();

    print_table(&["JAR A", "JAR B", "SHARED"], &rows);
}

/// Render method-level injections that land on the same target method.
pub(crate) fn render_mixin_conflicts(conflicts: &[MixinConflict]) {
    if conflicts.is_empty() {
        no_results("No method-level mixin conflicts found.");
        return;
    }

    println!(
        "{}",
        paint(Style::new().bold(), "Method-level mixin conflicts")
    );
    println!();

    let rows: Vec<_> = conflicts
        .iter()
        .flat_map(|conflict| {
            conflict.injections.iter().map(|injection| {
                vec![
                    cell(&conflict.target),
                    cell(&conflict.method),
                    styled_cell(dim(), &injection.jar),
                    styled_cell(dim(), &injection.mixin_class),
                    cell(&injection.annotation),
                    styled_cell(dim(), injection.at.as_deref().unwrap_or("-")),
                ]
            })
        })
        .collect();

    print_table(
        &["TARGET", "METHOD", "JAR", "MIXIN", "ANNOTATION", "AT"],
        &rows,
    );
}
