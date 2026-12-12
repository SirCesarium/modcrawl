//! The borderless table primitive every listing renders through.

use anstream::println;
use anstyle::{Color, Style};

use super::style::{bold, dim, muted, paint};
use super::text;

/// Horizontal alignment of a table cell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    /// Text starts at the column's left edge.
    Left,
    /// Text ends at the column's right edge.
    Right,
}

/// One table cell: the plain text plus the style it is painted with, so the
/// text can be wrapped before it is painted.
pub(crate) struct Cell {
    text: String,
    style: Style,
    align: Align,
}

/// A plain (unstyled) cell.
pub(crate) fn cell(text: &str) -> Cell {
    styled_cell(Style::new(), text)
}

/// A cell painted with `style`.
pub(crate) fn styled_cell(style: Style, text: &str) -> Cell {
    Cell {
        text: text::sanitize(text).into_owned(),
        style,
        align: Align::Left,
    }
}

/// A cell painted with `style` and aligned to the right edge of its column.
pub(crate) fn styled_right_cell(style: Style, text: &str) -> Cell {
    Cell {
        text: text::sanitize(text).into_owned(),
        style,
        align: Align::Right,
    }
}

/// Print a borderless table without a rule under the header.
///
/// Columns are shrunk to the terminal and long cells wrap, so a continuation
/// line starts under its own column instead of at the left margin. Without a
/// terminal (a pipe or a file) the columns keep their natural width and no
/// cell is wrapped.
pub(crate) fn print_plain_table(headers: &[&str], rows: &[Vec<Cell>]) {
    print_rows(headers, rows, false);
}

/// A bold colored section title, with an optional muted detail after it.
///
/// The title starts at the left margin so the rows below it stay greppable.
pub(crate) fn group_label(title: &str, detail: Option<&str>, color: Color) {
    println!();

    let mut line = paint(bold(color), &title.to_uppercase());

    if let Some(detail) = detail {
        line.push_str("  ");
        line.push_str(&paint(muted(), detail));
    }

    println!("{line}");
}

/// Shared body of the table renderers.
fn print_rows(headers: &[&str], rows: &[Vec<Cell>], rule: bool) {
    if rows.is_empty() {
        return;
    }

    Layout::measure(headers, rows.iter().map(Vec::as_slice)).print(headers, rows, rule);
}

/// Column widths measured over every row a table will ever print.
///
/// Pagination measures the complete table first, then prints one slice, so the
/// columns do not jump between pages.
pub(crate) struct Layout {
    widths: Vec<usize>,
    aligns: Vec<Align>,
}

impl Layout {
    /// Measure `headers` and every row in `rows`.
    pub(crate) fn measure<'a>(
        headers: &[&str],
        rows: impl IntoIterator<Item = &'a [Cell]>,
    ) -> Self {
        let floors: Vec<usize> = headers.iter().map(|h| text::width(h)).collect();
        let mut widths = floors.clone();
        let mut aligns = vec![Align::Left; headers.len()];
        let mut first = true;

        for row in rows {
            for (index, cell) in row.iter().enumerate() {
                if let Some(width) = widths.get_mut(index) {
                    *width = (*width).max(text::width(&cell.text));
                }

                if first && let Some(align) = aligns.get_mut(index) {
                    *align = cell.align;
                }
            }

            first = false;
        }

        if let Some(available) = text::terminal_width() {
            shrink(&mut widths, &floors, available);
        }

        Self { widths, aligns }
    }

    /// Print the header, optional rule, and `rows` with the measured widths.
    pub(crate) fn print(&self, headers: &[&str], rows: &[Vec<Cell>], rule: bool) {
        if rows.is_empty() {
            return;
        }

        let header_line: Vec<String> = headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let padded = match self.aligns[i] {
                    Align::Left => text::pad(&h.to_uppercase(), self.widths[i]),
                    Align::Right => text::pad_left(&h.to_uppercase(), self.widths[i]),
                };

                paint(dim(), &padded)
            })
            .collect();

        println!("{}", header_line.join("  "));

        if rule {
            print_rule(&self.widths);
        }

        for row in rows {
            let wrapped: Vec<Vec<String>> = row
                .iter()
                .enumerate()
                .map(|(i, cell)| text::wrap(&cell.text, self.widths[i]))
                .collect();
            let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);

            for line in 0..height {
                let cells: Vec<String> = wrapped
                    .iter()
                    .enumerate()
                    .map(|(i, lines)| {
                        let value = lines.get(line).map_or("", String::as_str);

                        let padded = match row[i].align {
                            Align::Left => text::pad(value, self.widths[i]),
                            Align::Right => text::pad_left(value, self.widths[i]),
                        };

                        paint(row[i].style, &padded)
                    })
                    .collect();

                println!("{}", cells.join("  "));
            }
        }
    }
}

/// Shrink `widths` until the columns and their two-space gaps fit in
/// `available`, giving up space on the widest column first and never going
/// below `floors`. When every column is already at its floor the table keeps
/// its natural width rather than losing its header.
fn shrink(widths: &mut [usize], floors: &[usize], available: usize) {
    loop {
        let total = widths.iter().sum::<usize>() + 2 * widths.len().saturating_sub(1);
        let Some(excess) = total.checked_sub(available) else {
            return;
        };
        if excess == 0 {
            return;
        }

        let Some(index) = (0..widths.len())
            .filter(|&i| widths[i] > floors[i])
            .max_by_key(|&i| widths[i])
        else {
            return;
        };

        let room = widths[index] - floors[index];
        widths[index] -= room.min(excess);
    }
}

/// Dashed rule under the header, stopping where the header text stops: the
/// padding after the last column is not counted. Dashed so it can't be
/// confused with the solid rules printed between JARs.
fn print_rule(widths: &[usize]) {
    let columns = widths
        .iter()
        .take(widths.len().saturating_sub(1))
        .map(|w| w + 2);
    let tail = widths.last().copied().unwrap_or(0);
    let total = columns.sum::<usize>() + tail;

    println!("{}", paint(dim(), &"╌".repeat(total)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_takes_space_from_the_widest_column() {
        let floors = [5, 4, 5];
        let mut widths = [40, 10, 120];

        shrink(&mut widths, &floors, 100);

        assert_eq!(widths.iter().sum::<usize>() + 4, 100);
        assert_eq!(widths, [40, 10, 46]);
    }

    #[test]
    fn shrink_never_goes_below_the_floors() {
        let floors = [5, 4, 7];
        let mut widths = [6, 4, 8];

        shrink(&mut widths, &floors, 10);

        assert_eq!(widths, [5, 4, 7]);
    }

    #[test]
    fn shrink_leaves_a_table_that_fits_untouched() {
        let floors = [3, 3];
        let mut widths = [40, 10];

        shrink(&mut widths, &floors, 100);

        assert_eq!(widths, [40, 10]);
    }
}
