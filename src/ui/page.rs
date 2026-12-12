//! One page of long text output, selected with flags instead of a pager.

use std::num::NonZeroUsize;
use std::ops::Range;

use anstream::println;

use super::style::{dim, paint};
use super::table::{Cell, Layout};

/// The slice of entries selected for one invocation.
pub(crate) struct Page {
    start: usize,
    end: usize,
    number: usize,
    pages: usize,
    total: usize,
    active: bool,
}

impl Page {
    /// Resolve the requested page for `total` entries.
    ///
    /// Pagination stays off in a pipe unless a paging flag was passed, and
    /// while everything fits on one page and no later page was requested. A
    /// page past the end clamps to the last page.
    #[must_use]
    pub(crate) fn resolve(
        total: usize,
        default_per_page: usize,
        page: Option<NonZeroUsize>,
        per_page: Option<NonZeroUsize>,
        no_paging: bool,
        stdout_is_terminal: bool,
    ) -> Self {
        let explicit = page.is_some() || per_page.is_some();
        let per_page = per_page.map_or(default_per_page, NonZeroUsize::get);
        let requested = page.map_or(1, NonZeroUsize::get);
        let active =
            !no_paging && (stdout_is_terminal || explicit) && (total > per_page || requested > 1);

        if !active {
            return Self {
                start: 0,
                end: total,
                number: 1,
                pages: 1,
                total,
                active: false,
            };
        }

        let pages = total.div_ceil(per_page).max(1);
        let number = requested.min(pages);
        let start = (number - 1) * per_page;

        Self {
            start,
            end: (start + per_page).min(total),
            number,
            pages,
            total,
            active: true,
        }
    }

    /// Zero-based index of the first entry on this page.
    #[must_use]
    pub(crate) fn start(&self) -> usize {
        self.start
    }

    /// Zero-based, exclusive index after the last entry on this page.
    #[must_use]
    pub(crate) fn end(&self) -> usize {
        self.end
    }

    /// The part of `start..start + len` that falls on this page, relative to
    /// `start`.
    fn within(&self, start: usize, len: usize) -> Option<Range<usize>> {
        let from = self.start.max(start);
        let to = self.end.min(start + len);

        (from < to).then(|| from - start..to - start)
    }

    /// Print the `Page 2/8 · 21-40 of 157 classes · next: --page 3` footer.
    pub(crate) fn footer(&self, singular: &str, plural: &str) {
        if !self.active || self.total == 0 {
            return;
        }

        let noun = if self.total == 1 { singular } else { plural };
        let shown = if self.end > self.start {
            format!("{}-{}", self.start + 1, self.end)
        } else {
            String::from("0")
        };

        let mut parts = vec![
            format!("Page {}/{}", self.number, self.pages),
            format!("{shown} of {} {noun}", self.total),
        ];

        if self.number > 1 {
            parts.push(format!("prev: --page {}", self.number - 1));
        }

        if self.number < self.pages {
            parts.push(format!("next: --page {}", self.number + 1));
        }

        println!();
        println!("{}", paint(dim(), &parts.join("  ·  ")));
    }
}

/// A table block with its own heading. A page that starts inside it repeats
/// the heading, so the rows never appear without a JAR banner or table header.
pub(crate) struct Section {
    /// Lines printed before `header` when another section already appeared on
    /// this page. The first section on a page starts without them.
    pub separator: Vec<String>,
    /// Lines printed above the table, repeated on every page that shows rows.
    pub header: Vec<String>,
    /// One row per displayed entry.
    pub rows: Vec<Vec<Cell>>,
    /// Lines printed after the table when the section ends on this page.
    pub footer: Vec<String>,
}

/// Render the requested page of a table split into sections.
///
/// Column widths are measured over every row, including rows on other pages,
/// so the columns stay put while the user changes pages.
pub(crate) fn render_table(
    headers: &[&str],
    rule: bool,
    sections: &[Section],
    page: &Page,
    singular: &str,
    plural: &str,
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

    let mut offset = 0;
    let mut printed = false;

    for section in sections {
        let len = section.rows.len();

        if let Some(range) = page.within(offset, len) {
            if printed {
                for line in &section.separator {
                    println!("{line}");
                }
            }

            for line in &section.header {
                println!("{line}");
            }

            layout.print(headers, &section.rows[range.clone()], rule);

            if range.end == len {
                for line in &section.footer {
                    println!("{line}");
                }
            }

            printed = true;
        }

        offset += len;
    }

    page.footer(singular, plural);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn per_page(value: usize) -> Option<NonZeroUsize> {
        NonZeroUsize::new(value)
    }

    #[test]
    fn output_that_fits_is_not_paginated() {
        let page = Page::resolve(10, 20, None, None, false, true);

        assert!(!page.active);
        assert_eq!((page.start, page.end), (0, 10));
    }

    #[test]
    fn output_over_the_limit_splits_into_pages() {
        let page = Page::resolve(45, 20, per_page(2), None, false, true);

        assert!(page.active);
        assert_eq!((page.start, page.end), (20, 40));
        assert_eq!(page.pages, 3);
    }

    #[test]
    fn a_page_past_the_end_clamps_to_the_last_page() {
        let page = Page::resolve(45, 20, per_page(9), None, false, true);

        assert_eq!(page.number, 3);
        assert_eq!((page.start, page.end), (40, 45));
    }

    #[test]
    fn no_paging_shows_everything() {
        let page = Page::resolve(45, 20, per_page(2), None, true, true);

        assert!(!page.active);
        assert_eq!((page.start, page.end), (0, 45));
    }

    #[test]
    fn a_pipe_gets_the_whole_output_by_default() {
        let page = Page::resolve(45, 20, None, None, false, false);

        assert!(!page.active);
        assert_eq!((page.start, page.end), (0, 45));
    }

    #[test]
    fn an_explicit_page_flag_pages_a_pipe() {
        let page = Page::resolve(45, 20, per_page(2), None, false, false);

        assert!(page.active);
        assert_eq!((page.start, page.end), (20, 40));
    }

    #[test]
    fn no_paging_wins_over_explicit_flags() {
        let page = Page::resolve(45, 20, per_page(2), None, true, false);

        assert!(!page.active);
        assert_eq!((page.start, page.end), (0, 45));
    }
}
