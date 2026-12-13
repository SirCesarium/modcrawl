//! `modcrawl dep` — the dependency report.

use anstream::println;
use anstyle::Style;

use super::lines::no_results;
use super::style::{PURPLE, RED, bold, dim, kind_color, kind_label, kind_style, paint};
use super::table::{cell, print_plain_table, styled_cell};
use crate::core::dep::types::{DepKind, DepReport, LoadOrder};

/// Display order for the dependency kinds in the summary line.
const KIND_ORDER: [DepKind; 7] = [
    DepKind::Required,
    DepKind::Optional,
    DepKind::Recommended,
    DepKind::Suggested,
    DepKind::LoadOrder,
    DepKind::Incompatible,
    DepKind::Discouraged,
];

/// Render one JAR's dependency report.
pub(crate) fn render(report: &DepReport, include_jar_in_jar: bool) {
    let has_jars = include_jar_in_jar && !report.jar_in_jar.is_empty();

    if report.dependencies.is_empty() && !has_jars {
        no_results("No dependencies found.");
        return;
    }

    if !report.dependencies.is_empty() {
        print_summary(report);
        println!();
        render_dependencies(report);
    }

    if has_jars {
        if !report.dependencies.is_empty() {
            println!();
        }

        render_jar_in_jar(report);
    }
}

/// `DEPENDENCIES  2 required  ·  1 incompatible`.
fn print_summary(report: &DepReport) {
    let detail = KIND_ORDER
        .iter()
        .filter_map(|kind| {
            let count = report
                .dependencies
                .iter()
                .filter(|dep| dep.kind == *kind)
                .count();

            (count > 0).then(|| paint(kind_style(*kind), &format!("{count} {}", kind_label(*kind))))
        })
        .collect::<Vec<_>>()
        .join("  ·  ");

    println!("{}  {detail}", paint(bold(PURPLE), "DEPENDENCIES"));
}

/// The `KIND / MOD / VERSION` table, kind first so the column is greppable.
fn render_dependencies(report: &DepReport) {
    let show_load_order = report
        .dependencies
        .iter()
        .any(|dep| dep.load_order.is_some());

    let rows: Vec<_> = report
        .dependencies
        .iter()
        .map(|dep| {
            let version = dep.version_range.to_string();

            let version_style = if kind_color(dep.kind) == RED {
                Style::new().fg_color(Some(RED))
            } else {
                dim()
            };

            let mut row = vec![
                styled_cell(kind_style(dep.kind), kind_label(dep.kind)),
                cell(&dep.name),
                styled_cell(version_style, &version),
            ];

            if show_load_order {
                row.push(cell(dep.load_order.map_or("", LoadOrder::label)));
            }

            row
        })
        .collect();

    let headers = if show_load_order {
        &["KIND", "MOD", "VERSION", "LOAD"][..]
    } else {
        &["KIND", "MOD", "VERSION"][..]
    };

    print_plain_table(headers, &rows);
}

/// The `EMBEDDED JAR` table for jar-in-jar payloads.
fn render_jar_in_jar(report: &DepReport) {
    let rows: Vec<_> = report
        .jar_in_jar
        .iter()
        .map(|jar| vec![cell(&jar.path)])
        .collect();

    print_plain_table(&["EMBEDDED JAR"], &rows);
}
