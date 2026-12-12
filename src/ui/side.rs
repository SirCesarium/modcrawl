//! `modcrawl side` — the side line and the file/side listing.

use anstream::println;

use super::labels::path_label_lines;
use super::style::{PURPLE, bold, muted, paint, side_label, side_style};
use super::text;
use crate::core::side::Side;

/// Width of the side column, wide enough for `unknown`.
const SIDE_WIDTH: usize = 7;

/// Render one side on its own line, colored by side.
pub(crate) fn render_one(side: Side) {
    println!("{}", paint(side_style(side), side_label(side)));
}

/// Render each `(file, side)` entry on one line, side first.
pub(crate) fn render(entries: &[(String, Side)]) {
    println!(
        "{}  {}",
        paint(bold(PURPLE), "SIDES"),
        paint(muted(), &text::count_label(entries.len(), "file", "files"))
    );

    let width = text::terminal_width().map(|columns| columns.saturating_sub(SIDE_WIDTH + 2));
    let blank = " ".repeat(SIDE_WIDTH);

    for (file, side) in entries {
        let label = text::pad(side_label(*side), SIDE_WIDTH);

        for (index, line) in path_label_lines(file, width).iter().enumerate() {
            if index == 0 {
                println!("{}  {line}", paint(side_style(*side), &label));
            } else {
                println!("{blank}  {line}");
            }
        }
    }
}
