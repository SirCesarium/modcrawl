//! Class listing: names, Java versions, and access flags.

use std::io::{Read, Seek};
use std::path::Path;

use java_class_rs::ClassAccessFlags;
use serde::Serialize;
use zipcrawl::ZipManager;

use super::parse::parse_class_header;
use super::scan::{ClassScan, scan_jar};
use crate::error::Result;

/// A class file found inside a JAR, with its Java version and access flags.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ClassEntry {
    /// Archive-relative path of the `.class` entry.
    pub name: String,
    /// Java class-file version rendered for display.
    pub java_version: String,
    /// Human-readable class access flags.
    pub access_flags: Vec<String>,
}

/// List all `.class` files in a JAR with basic metadata.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn list_classes(path: &Path) -> Result<Vec<ClassEntry>> {
    Ok(scan_classes(path)?.items)
}

/// List all `.class` files in a JAR supplied by a `Read` source.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn list_classes_reader<R: Read>(reader: &mut R) -> Result<Vec<ClassEntry>> {
    Ok(scan_classes_reader(reader)?.items)
}

/// List all `.class` files in a JAR and report the ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_classes(path: &Path) -> Result<ClassScan<ClassEntry>> {
    let mut manager = ZipManager::new(path)?;
    list_classes_impl(&mut manager)
}

/// List all `.class` files in a JAR supplied by a `Read` source and report the
/// ones that were skipped.
///
/// # Errors
///
/// Returns an error if the JAR cannot be read.
pub fn scan_classes_reader<R: Read>(reader: &mut R) -> Result<ClassScan<ClassEntry>> {
    let mut manager = ZipManager::from_reader(reader)?;
    list_classes_impl(&mut manager)
}

fn list_classes_impl<R: Read + Seek>(manager: &mut ZipManager<R>) -> Result<ClassScan<ClassEntry>> {
    scan_jar(
        manager,
        "",
        &[],
        &mut parse_class_header,
        &mut |header, name| {
            vec![ClassEntry {
                name: name.to_string(),
                java_version: java_version_string(header.major_version, header.minor_version),
                access_flags: format_class_access_flags(header.access_flags),
            }]
        },
    )
}

fn java_version_string(major: u16, _minor: u16) -> String {
    match major {
        45 => "1.1".to_string(),
        46 => "1.2".to_string(),
        47 => "1.3".to_string(),
        48 => "1.4".to_string(),
        49 => "5".to_string(),
        50 => "6".to_string(),
        51 => "7".to_string(),
        52 => "8".to_string(),
        53 => "9".to_string(),
        54 => "10".to_string(),
        55 => "11".to_string(),
        56 => "12".to_string(),
        57 => "13".to_string(),
        58 => "14".to_string(),
        59 => "15".to_string(),
        60 => "16".to_string(),
        61 => "17".to_string(),
        62 => "18".to_string(),
        63 => "19".to_string(),
        64 => "20".to_string(),
        65 => "21".to_string(),
        m if m > 65 => format!("{}+", m - 44),
        m => format!("{m}"),
    }
}

fn format_class_access_flags(flags: ClassAccessFlags) -> Vec<String> {
    let mut result = Vec::new();
    if flags.contains(ClassAccessFlags::PUBLIC) {
        result.push("public".to_string());
    }
    if flags.contains(ClassAccessFlags::FINAL) {
        result.push("final".to_string());
    }
    if flags.contains(ClassAccessFlags::ABSTRACT) {
        result.push("abstract".to_string());
    }
    if flags.contains(ClassAccessFlags::INTERFACE) {
        result.push("interface".to_string());
    }
    if flags.contains(ClassAccessFlags::ANNOTATION) {
        result.push("annotation".to_string());
    }
    if flags.contains(ClassAccessFlags::ENUM) {
        result.push("enum".to_string());
    }
    if flags.contains(ClassAccessFlags::SYNTHETIC) {
        result.push("synthetic".to_string());
    }
    if flags.contains(ClassAccessFlags::MODULE) {
        result.push("module".to_string());
    }
    result
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::Cursor;

    use crate::core::classfile::fixtures::{VALID_CLASS, jar, mixed_jar};

    use super::{list_classes_reader, scan_classes_reader};

    #[test]
    fn scan_reports_classes_that_could_not_be_parsed() {
        let scan = scan_classes_reader(&mut Cursor::new(mixed_jar())).unwrap();

        assert_eq!(scan.items.len(), 1);
        assert_eq!(scan.items[0].name, "com/example/Valid.class");

        assert_eq!(scan.skipped.len(), 1);
        assert_eq!(scan.skipped[0].name, "com/example/Broken.class");
        assert_ne!(scan.skipped[0].reason, "");
    }

    #[test]
    fn list_classes_still_returns_only_parsed_classes() {
        let entries = list_classes_reader(&mut Cursor::new(mixed_jar())).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "com/example/Valid.class");
    }

    #[test]
    fn classes_in_embedded_jars_are_labeled_with_their_jar() {
        let nested = jar(&[("com/example/Inner.class", VALID_CLASS)]);
        let outer = jar(&[
            ("com/example/Outer.class", VALID_CLASS),
            ("META-INF/jarjar/inner.jar", &nested),
        ]);

        let entries = list_classes_reader(&mut Cursor::new(outer)).unwrap();
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();

        assert_eq!(names.len(), 2);
        assert!(names.contains(&"com/example/Outer.class"));
        assert!(
            names.contains(&"META-INF/jarjar/inner.jar!/com/example/Inner.class"),
            "nested class keeps its jar as a prefix, got {names:?}"
        );
    }
}
