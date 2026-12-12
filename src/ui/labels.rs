//! Display-only short labels derived from archive and class paths.

use super::style::{dim, fg, paint};
use super::text;

/// A file path with its directory muted so the file name stands out.
pub(crate) fn path_label(path: &str) -> String {
    match path.rfind(['/', '\\']) {
        Some(index) => {
            let (dir, rest) = path.split_at(index);
            let (separator, base) = rest.split_at(1);

            format!(
                "{}{}{}",
                paint(dim(), dir),
                paint(dim(), separator),
                paint(fg(), base)
            )
        }
        None => paint(fg(), path),
    }
}

/// A file path painted per wrapped line, so a long path never wraps back to
/// the margin mid-escape-sequence.
pub(crate) fn path_label_lines(path: &str, columns: Option<usize>) -> Vec<String> {
    columns.map_or_else(
        || vec![path_label(path)],
        |columns| {
            text::wrap(path, columns)
                .into_iter()
                .map(|line| path_label(&line))
                .collect()
        },
    )
}

/// Last path segment, with a `.jar` suffix removed.
pub(crate) fn short_jar(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);

    name.strip_suffix(".jar").unwrap_or(name)
}

/// The last two segments of a class path, so a deep package stays scannable.
pub(crate) fn short_class(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((parent, name)) => {
            let parent = parent.rsplit('/').next().unwrap_or(parent);

            format!("{parent}/{name}")
        }
        None => path.to_owned(),
    }
}

/// Drop everything up to the first `/mixin/` segment.
pub(crate) fn mixin_tail(path: &str) -> &str {
    const MARKER: &str = "/mixin/";

    path.find(MARKER)
        .map_or(path, |index| &path[index + MARKER.len()..])
}
