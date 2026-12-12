//! Table blocks for the human-readable renderers.

use anstream::println;

use super::table::{Cell, Layout};

/// The rows selected for one render.
pub(crate) struct Page;

impl Page {
    /// Show every row.
    #[must_use]
    pub(crate) fn all() -> Self {
        Self
    }
}

/// A table block with its own heading, so rows never appear without a JAR
/// banner or table header.
pub(crate) struct Section {
    /// Lines printed before `header` when another section already appeared.
    pub separator: Vec<String>,
    /// Lines printed above the table.
    pub header: Vec<String>,
    /// One row per displayed entry.
    pub rows: Vec<Vec<Cell>>,
    /// Lines printed after the table.
    pub footer: Vec<String>,
}

/// Render a table split into sections.
///
/// Column widths are measured over every row so the columns stay put across
/// sections.
pub(crate) fn render_table(
    headers: &[&str],
    rule: bool,
    sections: &[Section],
    _page: &Page,
    _singular: &str,
    _plural: &str,
) {
    if sections.is_empty() {
        return;
    }

    let layout = Layout::measure(
        headers,
        sections
            .iter()
            .flat_map(|section| section.rows.iter().map(Vec::as_slice)),
    );

    let mut printed = false;

    for section in sections {
        if section.rows.is_empty() {
            continue;
        }

        if printed {
            for line in &section.separator {
                println!("{line}");
            }
        }

        for line in &section.header {
            println!("{line}");
        }

        layout.print(headers, &section.rows, rule);

        for line in &section.footer {
            println!("{line}");
        }

        printed = true;
    }
}
