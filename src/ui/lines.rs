//! Shared single-line output: file banner, "nothing found" note, read error.

use std::fmt;

#[cfg(feature = "classfile")]
use crate::core::classfile::SkippedClass;
use anstream::{eprintln, println};
use anstyle::Style;

use super::style::{PURPLE, bold, dim, muted, paint};
use super::text;

/// Width of the rule above each JAR when the terminal width is unknown.
const RULE_FALLBACK: usize = 60;
const RULE_MAX: usize = 100;

/// Banner above each JAR in a multi-file run: the path in brackets and a blank
/// line that separates it from the block below. The file name stays bright
/// while the directory recedes.
pub(crate) fn file_header(path: &str) {
    for line in file_header_lines(path) {
        println!("{line}");
    }
}

/// Blank line and rule that separate two JAR blocks. Print it only when a block
/// follows another one on the page; the first block starts without it.
pub(crate) fn file_separator() {
    for line in file_separator_lines() {
        println!("{line}");
    }
}

/// The lines [`file_header`] prints, for callers that buffer a page section.
pub(crate) fn file_header_lines(path: &str) -> Vec<String> {
    let (directory, file) = match path.rfind('/') {
        Some(index) => path.split_at(index + 1),
        None => ("", path),
    };

    vec![
        format!(
            "{} {}{} {}",
            paint(bold(PURPLE), "["),
            paint(muted(), directory),
            paint(Style::new().bold(), file),
            paint(bold(PURPLE), "]")
        ),
        String::new(),
    ]
}

/// The lines [`file_separator`] prints.
pub(crate) fn file_separator_lines() -> Vec<String> {
    vec![String::new(), paint(dim(), &"─".repeat(rule_width()))]
}

/// A rule wide enough to read as a section break without spanning the whole
/// screen.
fn rule_width() -> usize {
    text::terminal_width()
        .unwrap_or(RULE_FALLBACK)
        .min(RULE_MAX)
}

/// Note that a search produced nothing. On stderr, so piped stdout stays clean.
pub(crate) fn no_results(msg: &str) {
    let style = Style::new()
        .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Yellow)))
        .dimmed();

    eprintln!("{}", paint(style, msg));
}

/// Report class files that were skipped while scanning a JAR. On stderr, so
/// piped stdout (including `--json`) stays clean.
#[cfg(feature = "classfile")]
pub(crate) fn skipped_classes(path: &str, skipped: &[SkippedClass]) {
    if skipped.is_empty() {
        return;
    }

    let style = Style::new()
        .fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Yellow)))
        .dimmed();

    eprintln!(
        "{}",
        paint(
            style,
            &format!(
                "warning: {path}: {} class file(s) could not be parsed",
                skipped.len()
            )
        )
    );

    for class in skipped {
        let reason = text::sanitize(&class.reason);

        eprintln!("  {}: {reason}", paint(dim(), &class.name));
    }
}

/// Report a file that could not be read: path in bold, reason in red, on
/// stderr. The path is not repeated when the reason already names it.
pub(crate) fn file_error(path: &str, err: &dyn fmt::Display) {
    let path_style = Style::new().bold();
    let err_style = Style::new().fg_color(Some(anstyle::Color::Ansi(anstyle::AnsiColor::Red)));
    let message = err.to_string();

    if !path.is_empty() && message.starts_with(path) {
        eprintln!("{}", paint(err_style, &message));
        return;
    }

    eprintln!(
        "{}: {}",
        paint(path_style, path),
        paint(err_style, &message)
    );
}
