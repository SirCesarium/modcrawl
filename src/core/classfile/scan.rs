//! Shared scanning: archive walking, byte pre-filters, and guarded parsing.

use std::any::Any;
use std::io::{Read, Seek};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::result::Result as StdResult;

use serde::Serialize;
use zipcrawl::ZipManager;

use crate::core::embedded::visit_embedded;
use crate::error::{Error, Result};

/// Result of scanning the class files in a JAR.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ClassScan<T> {
    /// Entries collected from class files that parsed successfully.
    pub items: Vec<T>,
    /// Class files that could not be parsed and were skipped.
    pub skipped: Vec<SkippedClass>,
}

/// A class file that was skipped during a scan.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct SkippedClass {
    /// Archive-relative path of the `.class` entry.
    pub name: String,
    /// Why the class file could not be parsed.
    pub reason: String,
}

pub(super) fn is_class_entry(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("class"))
}

const MAX_CLASS_SIZE: usize = 32 * 1024 * 1024;

/// Whether `haystack` contains `needle`.
pub(super) fn has_needle(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }

    let Some(last_start) = haystack.len().checked_sub(needle.len()) else {
        return false;
    };

    let mut offset = 0;
    while offset <= last_start {
        let Some(position) = haystack[offset..=last_start]
            .iter()
            .position(|byte| *byte == needle[0])
        else {
            return false;
        };

        let start = offset + position;
        if haystack[start..].starts_with(needle) {
            return true;
        }

        offset = start + 1;
    }

    false
}

/// Whether `haystack` contains at least one of `needles`.
///
/// Used as a byte-level pre-filter: a class that lacks every needle cannot
/// produce a match, so parsing it would only cost time.
pub(super) fn has_any_needle(haystack: &[u8], needles: &[&[u8]]) -> bool {
    needles.iter().any(|needle| has_needle(haystack, needle))
}

/// Run a parser, turning a panic into a skip reason instead of aborting the
/// whole archive.
pub(super) fn parse_guarded<P>(
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    bytes: &[u8],
) -> StdResult<P, String> {
    match panic::catch_unwind(AssertUnwindSafe(|| parse(bytes))) {
        Ok(result) => result,
        Err(payload) => Err(format!(
            "class parser panicked: {}",
            panic_message(payload.as_ref())
        )),
    }
}

/// Read one class entry, returning `None` when it is larger than
/// [`MAX_CLASS_SIZE`].
pub(super) fn read_class_bytes<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    name: &str,
    size: u64,
) -> Result<Option<Vec<u8>>> {
    let capacity = usize::try_from(size)
        .unwrap_or(MAX_CLASS_SIZE)
        .min(MAX_CLASS_SIZE);
    let mut bytes = Vec::with_capacity(capacity);

    let file = manager.open_file(name)?;
    let read = file
        .take((MAX_CLASS_SIZE as u64) + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::Io)?;

    if read > MAX_CLASS_SIZE {
        return Ok(None);
    }

    Ok(Some(bytes))
}

/// Scan every `.class` entry in `manager` and in the jars embedded in it,
/// collecting what `collect` returns for each parsed class and recording every
/// class that was skipped.
///
/// A class found in an embedded jar is labeled `<jar>!/<entry>` so it stays
/// traceable to the artifact that ships it.
pub(super) fn scan_jar<R, P, T>(
    manager: &mut ZipManager<R>,
    prefix: &str,
    needles: &[&[u8]],
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    collect: &mut impl FnMut(&P, &str) -> Vec<T>,
) -> Result<ClassScan<T>>
where
    R: Read + Seek,
{
    let mut scan = scan_entries(manager, prefix, needles, parse, collect)?;

    visit_embedded(manager, |path, nested| {
        let embedded = scan_entries(
            nested,
            &format!("{prefix}{path}!/"),
            needles,
            parse,
            collect,
        )?;
        scan.items.extend(embedded.items);
        scan.skipped.extend(embedded.skipped);

        Ok(false)
    })?;

    Ok(scan)
}

/// Scan the `.class` entries of a single archive level.
fn scan_entries<R, P, T>(
    manager: &mut ZipManager<R>,
    prefix: &str,
    needles: &[&[u8]],
    parse: &mut impl FnMut(&[u8]) -> StdResult<P, String>,
    collect: &mut impl FnMut(&P, &str) -> Vec<T>,
) -> Result<ClassScan<T>>
where
    R: Read + Seek,
{
    let entries = manager.entries()?;
    let mut items = Vec::new();
    let mut skipped = Vec::new();

    for entry in &entries {
        if !is_class_entry(&entry.name) || entry.is_dir {
            continue;
        }

        let label = format!("{prefix}{}", entry.name);

        let Some(bytes) = read_class_bytes(manager, &entry.name, entry.size)? else {
            skipped.push(SkippedClass {
                name: label,
                reason: format!("exceeds the maximum class size of {MAX_CLASS_SIZE} bytes"),
            });
            continue;
        };

        if !needles.is_empty() && !has_any_needle(&bytes, needles) {
            continue;
        }

        match parse_guarded(parse, &bytes) {
            Ok(parsed) => items.extend(collect(&parsed, &label)),
            Err(reason) => skipped.push(SkippedClass {
                name: label,
                reason,
            }),
        }
    }

    Ok(ClassScan { items, skipped })
}

/// Best-effort text from a caught panic payload.
fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        String::from("unknown panic")
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::Cursor;

    use crate::core::classfile::fixtures::mixed_jar;
    use crate::core::classfile::{
        scan_grep_complete_reader, scan_grep_reader, scan_mixins_complete_reader,
        scan_mixins_reader,
    };

    use super::has_needle;

    #[test]
    fn grep_and_mixins_report_the_same_skips() {
        let mut cursor = Cursor::new(mixed_jar());
        let grep = scan_grep_complete_reader(&mut cursor, "java/lang/Object").unwrap();
        assert_eq!(grep.skipped.len(), 1);

        let mut cursor = Cursor::new(mixed_jar());
        let mixins = scan_mixins_complete_reader(&mut cursor).unwrap();
        assert_eq!(mixins.skipped.len(), 1);
    }

    #[test]
    fn prefilters_skip_classes_that_cannot_match() {
        let mut cursor = Cursor::new(mixed_jar());
        let grep = scan_grep_reader(&mut cursor, "java/lang/Object").unwrap();

        // The broken entry does not contain the pattern, so it is not a
        // candidate and is not reported as a parse failure.
        assert!(grep.skipped.is_empty());

        let mut cursor = Cursor::new(mixed_jar());
        let mixins = scan_mixins_reader(&mut cursor).unwrap();
        assert!(mixins.skipped.is_empty());
    }

    #[test]
    fn needle_search_handles_edges() {
        assert!(has_needle(b"abcdef", b"cd"));
        assert!(has_needle(b"abc", b"abc"));
        assert!(!has_needle(b"abc", b"abcd"));
        assert!(!has_needle(b"", b"a"));
        assert!(has_needle(b"abc", b""));
        assert!(!has_needle(b"aaac", b"aab"));
        assert!(has_needle(b"aaab", b"aab"));
    }
}
