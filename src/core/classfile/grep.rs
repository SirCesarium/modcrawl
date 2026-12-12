//! Constant-pool search behind the `grep` command.

use std::io::{Read, Seek};
use std::path::Path;

use java_class_rs::{ClassFile, ConstantPoolEntry};
use serde::Serialize;
use zipcrawl::ZipManager;

use super::parse::parse_full_class;
use super::pool::{resolve_ref, resolve_utf8};
use super::scan::{ClassScan, scan_jar};
use crate::error::Result;

/// A constant-pool value that matched a `grep` pattern.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct GrepMatch {
    /// Class file that contains the matching constant.
    pub class_file: String,
    /// Constant-pool tag of the matching entry.
    pub pool_tag: String,
    /// Decoded constant value.
    pub value: String,
}

/// Search the constant pool of all `.class` files in a JAR for a pattern.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn grep(path: &Path, pattern: &str) -> Result<Vec<GrepMatch>> {
    Ok(scan_grep(path, pattern)?.items)
}

/// Search the constant pool of all `.class` files in a JAR supplied by a
/// `Read` source.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn grep_reader<R: Read>(reader: &mut R, pattern: &str) -> Result<Vec<GrepMatch>> {
    Ok(scan_grep_reader(reader, pattern)?.items)
}

/// Search the constant pool of all `.class` files in a JAR and report the ones
/// that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_grep(path: &Path, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::new(path)?;
    grep_impl(&mut manager, pattern, true)
}

/// Search the constant pool of every class in a JAR, parsing classes the
/// byte-level pre-filter would have skipped.
///
/// This is the complete form of [`scan_grep`], meant for callers that must
/// validate every class file such as `--strict`.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
#[cfg(any(feature = "cli", test))]
pub(crate) fn scan_grep_complete(path: &Path, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::new(path)?;
    grep_impl(&mut manager, pattern, false)
}

/// Search the constant pool of all `.class` files in a JAR supplied by a
/// `Read` source and report the ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_grep_reader<R: Read>(reader: &mut R, pattern: &str) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::from_reader(reader)?;
    grep_impl(&mut manager, pattern, true)
}

/// Reader counterpart of [`scan_grep_complete`].
///
/// # Errors
///
/// Returns an error if the archive cannot be read.
#[cfg(any(feature = "cli", test))]
pub(crate) fn scan_grep_complete_reader<R: Read>(
    reader: &mut R,
    pattern: &str,
) -> Result<ClassScan<GrepMatch>> {
    let mut manager = ZipManager::from_reader(reader)?;
    grep_impl(&mut manager, pattern, false)
}

fn grep_impl<R: Read + Seek>(
    manager: &mut ZipManager<R>,
    pattern: &str,
    prefilter: bool,
) -> Result<ClassScan<GrepMatch>> {
    // Refs are compared as `class.name:descriptor`, a string assembled during
    // the scan, so a pattern containing one of those separators can match
    // without appearing as raw bytes. Non-ASCII text is stored as modified
    // UTF-8, so only separator-free ASCII patterns can be pre-filtered.
    let needles: Vec<&[u8]> = if prefilter && pattern.is_ascii() && !pattern.contains(['.', ':']) {
        vec![pattern.as_bytes()]
    } else {
        Vec::new()
    };

    scan_jar(
        manager,
        "",
        &needles,
        &mut parse_full_class,
        &mut |cf, name| search_constant_pool(cf, name, pattern),
    )
}

fn search_constant_pool(cf: &ClassFile, class_name: &str, pattern: &str) -> Vec<GrepMatch> {
    let mut results = Vec::new();

    for entry in &cf.constant_pool {
        if let ConstantPoolEntry::Utf8(utf8) = entry
            && utf8.value.contains(pattern)
        {
            results.push(GrepMatch {
                class_file: class_name.to_string(),
                pool_tag: "Utf8".to_string(),
                value: utf8.value.clone(),
            });
        }
    }

    for entry in &cf.constant_pool {
        match entry {
            ConstantPoolEntry::Class(info) => {
                if let Some(name) = resolve_utf8(&cf.constant_pool, info.name_index)
                    && name.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "Class".to_string(),
                        value: name,
                    });
                }
            }
            ConstantPoolEntry::Methodref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "MethodRef".to_string(),
                        value: resolved,
                    });
                }
            }
            ConstantPoolEntry::Fieldref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "FieldRef".to_string(),
                        value: resolved,
                    });
                }
            }
            ConstantPoolEntry::InterfaceMethodref(info) => {
                if let Some(resolved) = resolve_ref(
                    &cf.constant_pool,
                    info.class_index,
                    info.name_and_type_index,
                ) && resolved.contains(pattern)
                {
                    results.push(GrepMatch {
                        class_file: class_name.to_string(),
                        pool_tag: "InterfaceMethodRef".to_string(),
                        value: resolved,
                    });
                }
            }
            _ => {}
        }
    }

    results
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::Cursor;

    use crate::core::classfile::fixtures::{BROKEN_CLASS, VALID_CLASS, class_with_methodref, jar};

    use super::{GrepMatch, scan_grep_complete_reader, scan_grep_reader};

    fn values(items: &[GrepMatch]) -> Vec<(&str, &str, &str)> {
        items
            .iter()
            .map(|item| {
                (
                    item.class_file.as_str(),
                    item.pool_tag.as_str(),
                    item.value.as_str(),
                )
            })
            .collect()
    }

    #[test]
    fn prefiltered_scan_agrees_with_the_complete_scan() {
        let method_ref = class_with_methodref();
        let archive = jar(&[
            ("a/B.class", method_ref.as_slice()),
            ("com/example/Valid.class", VALID_CLASS),
            ("com/example/Broken.class", BROKEN_CLASS),
        ]);

        // Separators, empty input, text that is not ASCII, and patterns that
        // only exist after a ref is assembled.
        let patterns = [
            "",
            "a/B",
            "a/B.c",
            "B.c:()V",
            "c:()V",
            "()V",
            ".",
            ":",
            "java/lang",
            "missing",
            "not a class",
            "ñ",
            "😀",
        ];

        for pattern in patterns {
            let mut fast = Cursor::new(archive.clone());
            let fast = scan_grep_reader(&mut fast, pattern).unwrap();

            let mut complete = Cursor::new(archive.clone());
            let complete = scan_grep_complete_reader(&mut complete, pattern).unwrap();

            assert_eq!(
                values(&fast.items),
                values(&complete.items),
                "pattern {pattern:?} diverged"
            );
        }

        // Guard against an empty corpus satisfying the comparison above.
        let mut probe = Cursor::new(archive);
        let probe = scan_grep_reader(&mut probe, "a/B.c").unwrap();
        assert_eq!(values(&probe.items).len(), 1);
    }

    #[test]
    fn grep_prefilter_keeps_matches_that_span_reference_parts() {
        let bytes = class_with_methodref();
        let jar = jar(&[("a/B.class", bytes.as_slice())]);

        // A ref is compared as `class.name:descriptor`, so these patterns only
        // exist after the scan joins the constant-pool entries.
        for pattern in ["a/B.c", "c:()V"] {
            let mut cursor = Cursor::new(jar.clone());
            let scan = scan_grep_reader(&mut cursor, pattern).unwrap();

            assert_eq!(scan.items.len(), 1, "pattern {pattern:?} should match");
            assert_eq!(scan.items[0].pool_tag, "MethodRef");
        }
    }
}
