//! Duplicate-class detection.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};
use std::path::Path;

use serde::Serialize;
use zipcrawl::ZipManager;

use super::scan::is_class_entry;
use crate::core::embedded::visit_embedded;
use crate::error::Result;

/// A class entry that appears in more than one JAR.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct DupEntry {
    /// Archive-relative path of the duplicated class.
    pub class_name: String,
    /// Labels of the JARs that contain the same class.
    pub files: Vec<String>,
    /// Whether at least two holders store different bytes for this class.
    pub differs: bool,
    /// Content fingerprint per holder, parallel to `files`; not serialized.
    #[serde(skip)]
    pub(crate) fingerprints: Vec<Fingerprint>,
}

impl DupEntry {
    /// Creates an entry from a class name and the JARs that contain it.
    ///
    /// The entry starts as identical-only; duplicate detection fills the
    /// fingerprint data when it assembles real results.
    #[must_use]
    pub fn new(class_name: impl Into<String>, files: Vec<String>) -> Self {
        Self {
            class_name: class_name.into(),
            files,
            differs: false,
            fingerprints: Vec::new(),
        }
    }
}

/// Size and CRC32 of one class entry, taken from the ZIP central directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    size: u64,
    crc: u32,
}

/// A pair of JARs that share one or more classes, with the list of shared classes.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ConflictEntry {
    /// Label of the first JAR (lexicographically smaller).
    pub file_a: String,
    /// Label of the second JAR.
    pub file_b: String,
    /// Classes shared by both JARs.
    pub classes: Vec<String>,
    /// Number of shared classes whose bytes differ between the two JARs.
    pub differing_classes: usize,
}

/// Group duplicate entries by conflicting JAR pair.
///
/// Each `ConflictEntry` names two JARs (`file_a` ≤ `file_b` lexicographically)
/// and the classes they share.  Pairs where both labels are identical are
/// excluded.
#[must_use]
pub fn group_conflicts(entries: &[DupEntry]) -> Vec<ConflictEntry> {
    let mut map: BTreeMap<(String, String), (Vec<String>, usize)> = BTreeMap::new();

    for entry in entries {
        for i in 0..entry.files.len() {
            for j in (i + 1)..entry.files.len() {
                let (a, b) = if entry.files[i] <= entry.files[j] {
                    (entry.files[i].clone(), entry.files[j].clone())
                } else {
                    (entry.files[j].clone(), entry.files[i].clone())
                };

                if a == b {
                    continue;
                }

                let slot = map.entry((a, b)).or_default();
                slot.0.push(entry.class_name.clone());

                if entry.fingerprints.get(i) != entry.fingerprints.get(j) {
                    slot.1 += 1;
                }
            }
        }
    }

    map.into_iter()
        .map(
            |((file_a, file_b), (classes, differing_classes))| ConflictEntry {
                file_a,
                file_b,
                classes,
                differing_classes,
            },
        )
        .collect()
}

/// Collects class entries across archives, one archive at a time.
///
/// An aggregating command processes several inputs, so it needs to add them
/// individually and report which one failed instead of aborting the run.
#[derive(Default)]
pub(crate) struct ClassIndex {
    classes: BTreeMap<String, Vec<Holder>>,
}

/// One archive that holds a class, with the fingerprint from its central directory.
struct Holder {
    label: String,
    fingerprint: Fingerprint,
}

impl ClassIndex {
    /// Add every `.class` entry in the JAR at `path`, embedded jars included.
    ///
    /// # Errors
    ///
    /// Returns an error if the JAR cannot be read.
    pub(crate) fn add_path(&mut self, path: &Path) -> Result<()> {
        let mut manager = ZipManager::new(path)?;

        let label = path.to_string_lossy().to_string();

        self.add_manager(&mut manager, &label)
    }

    /// Add every `.class` entry in an in-memory archive labeled by name.
    ///
    /// # Errors
    ///
    /// Returns an error if the buffer is not a valid ZIP archive.
    pub(crate) fn add_buffer(&mut self, label: &str, bytes: &[u8]) -> Result<()> {
        let mut cursor = Cursor::new(bytes);
        let mut manager = ZipManager::from_reader(&mut cursor)?;

        self.add_manager(&mut manager, label)
    }

    fn add_manager<R: Read + Seek>(
        &mut self,
        manager: &mut ZipManager<R>,
        label: &str,
    ) -> Result<()> {
        self.add_entries(manager, label)?;

        // The nested jar is a second holder of the same class names, so it
        // needs its own label to be told apart from the outer file.
        visit_embedded(manager, |path, nested| {
            self.add_entries(nested, &format!("{label}!/{path}"))?;

            Ok(false)
        })
    }

    fn add_entries<R: Read + Seek>(
        &mut self,
        manager: &mut ZipManager<R>,
        label: &str,
    ) -> Result<()> {
        let entries = manager.entries()?;

        for entry in &entries {
            if is_class_entry(&entry.name) && !entry.is_dir {
                let holders = self.classes.entry(entry.name.clone()).or_default();
                if !holders.iter().any(|holder| holder.label == label) {
                    holders.push(Holder {
                        label: label.to_string(),
                        fingerprint: Fingerprint {
                            size: entry.size,
                            crc: entry.crc,
                        },
                    });
                }
            }
        }

        Ok(())
    }

    /// Fold another index into this one.
    ///
    /// Merging in input order keeps each class's holder list in the same order
    /// a single serial pass would produce.
    #[cfg(any(feature = "cli", test))]
    pub(crate) fn merge(&mut self, other: Self) {
        for (class_name, incoming) in other.classes {
            let known = self.classes.entry(class_name).or_default();

            for holder in incoming {
                if !known.iter().any(|existing| existing.label == holder.label) {
                    known.push(holder);
                }
            }
        }
    }

    /// Classes that appear in more than one archive.
    pub(crate) fn into_duplicates(self) -> Vec<DupEntry> {
        self.classes
            .into_iter()
            .filter(|(_, holders)| holders.len() > 1)
            .map(|(class_name, holders)| {
                let differs = has_differing_content(&holders);
                let fingerprints = holders.iter().map(|holder| holder.fingerprint).collect();

                DupEntry {
                    class_name,
                    files: holders.into_iter().map(|holder| holder.label).collect(),
                    differs,
                    fingerprints,
                }
            })
            .collect()
    }
}

/// Whether any holder stores a different size or CRC32 for the same class.
fn has_differing_content(holders: &[Holder]) -> bool {
    let Some(first) = holders.first() else {
        return false;
    };

    holders
        .iter()
        .any(|holder| holder.fingerprint != first.fingerprint)
}

/// Find duplicate class entries across multiple JARs on disk.
///
/// # Errors
///
/// Returns an error if any JAR cannot be read.
pub fn find_duplicates(paths: &[&Path]) -> Result<Vec<DupEntry>> {
    let mut index = ClassIndex::default();

    for &path in paths {
        index.add_path(path)?;
    }

    Ok(index.into_duplicates())
}

/// Find duplicate class entries across in-memory JARs labeled by name.
///
/// # Errors
///
/// Returns an error if any buffer is not a valid ZIP archive.
pub fn find_duplicates_buffers(jars: &[(&str, &[u8])]) -> Result<Vec<DupEntry>> {
    let mut index = ClassIndex::default();

    for &(label, bytes) in jars {
        index.add_buffer(label, bytes)?;
    }

    Ok(index.into_duplicates())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::Write;
    use std::process;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    /// A valid class file header plus padding: `collect_classes` only inspects
    /// entry names, so the body is never parsed.
    const FAKE_CLASS: &[u8] = b"\xca\xfe\xba\xbe\x00\x00\x00\x34 padding";
    const FAKE_CLASS_V2: &[u8] = b"\xca\xfe\xba\xbe\x00\x00\x00\x34 different";

    /// Build a JAR entirely in memory from `(entry name, contents)` pairs.
    fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));

        for (name, contents) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(contents).unwrap();
        }

        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn buffers_report_classes_shared_between_jars() {
        let a = jar(&[
            ("com/example/Shared.class", FAKE_CLASS),
            ("com/example/OnlyInA.class", FAKE_CLASS),
        ]);
        let b = jar(&[("com/example/Shared.class", FAKE_CLASS)]);

        let entries = find_duplicates_buffers(&[("a.jar", &a), ("b.jar", &b)]).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].class_name, "com/example/Shared.class");
        assert_eq!(entries[0].files, ["a.jar", "b.jar"]);
    }

    #[test]
    fn buffers_single_jar_yields_no_dupes() {
        let a = jar(&[("com/example/Only.class", FAKE_CLASS)]);

        assert!(
            find_duplicates_buffers(&[("a.jar", &a)])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn buffers_empty_input_yields_no_dupes() {
        assert!(find_duplicates_buffers(&[]).unwrap().is_empty());
    }

    #[test]
    fn byte_identical_copies_are_not_marked_as_differing() {
        let a = jar(&[("com/example/Same.class", FAKE_CLASS)]);
        let b = jar(&[("com/example/Same.class", FAKE_CLASS)]);

        let entries = find_duplicates_buffers(&[("a.jar", &a), ("b.jar", &b)]).unwrap();

        assert_eq!(entries.len(), 1);
        assert!(!entries[0].differs);
    }

    #[test]
    fn changed_copies_are_marked_as_differing() {
        let a = jar(&[("com/example/Same.class", FAKE_CLASS)]);
        let b = jar(&[("com/example/Same.class", FAKE_CLASS_V2)]);

        let entries = find_duplicates_buffers(&[("a.jar", &a), ("b.jar", &b)]).unwrap();

        assert_eq!(entries.len(), 1);
        assert!(entries[0].differs);
    }

    #[test]
    fn conflict_pairs_count_only_differing_classes() {
        let a = jar(&[
            ("com/example/Same.class", FAKE_CLASS),
            ("com/example/Changed.class", FAKE_CLASS),
        ]);
        let b = jar(&[
            ("com/example/Same.class", FAKE_CLASS),
            ("com/example/Changed.class", FAKE_CLASS_V2),
        ]);

        let entries = find_duplicates_buffers(&[("a.jar", &a), ("b.jar", &b)]).unwrap();
        let pairs = group_conflicts(&entries);

        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].classes.len(), 2);
        assert_eq!(pairs[0].differing_classes, 1);
    }

    #[test]
    fn a_class_in_both_the_outer_and_an_embedded_jar_is_reported() {
        let nested = jar(&[("com/example/Shared.class", FAKE_CLASS)]);
        let outer = jar(&[
            ("com/example/Shared.class", FAKE_CLASS),
            ("META-INF/jarjar/inner.jar", &nested),
        ]);

        let entries = find_duplicates_buffers(&[("a.jar", &outer)]).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].class_name, "com/example/Shared.class");
        assert_eq!(
            entries[0].files,
            ["a.jar", "a.jar!/META-INF/jarjar/inner.jar"]
        );
    }

    #[test]
    fn an_embedded_jar_on_its_own_is_not_a_duplicate() {
        let nested = jar(&[("com/example/Only.class", FAKE_CLASS)]);
        let outer = jar(&[("META-INF/jarjar/inner.jar", &nested)]);

        assert!(
            find_duplicates_buffers(&[("a.jar", &outer)])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn paths_with_same_file_name_stay_distinct() {
        let pid = process::id();
        let root = env::temp_dir().join(format!("modcrawl_dupes_same_name_{pid}"));
        let client = root.join("client");
        let server = root.join("server");
        fs::create_dir_all(&client).unwrap();
        fs::create_dir_all(&server).unwrap();

        let bytes = jar(&[("com/example/Shared.class", FAKE_CLASS)]);
        let client_jar = client.join("foo.jar");
        let server_jar = server.join("foo.jar");
        fs::write(&client_jar, &bytes).unwrap();
        fs::write(&server_jar, &bytes).unwrap();

        let entries = find_duplicates(&[&client_jar, &server_jar]).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].files,
            [
                client_jar.to_string_lossy().to_string(),
                server_jar.to_string_lossy().to_string()
            ]
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn adding_the_same_archive_twice_does_not_duplicate_its_label() {
        let pid = process::id();
        let path = env::temp_dir().join(format!("modcrawl_dupes_same_archive_{pid}.jar"));
        fs::write(&path, jar(&[("com/example/Only.class", FAKE_CLASS)])).unwrap();

        let entries = find_duplicates(&[&path, &path]).unwrap();

        assert!(entries.is_empty());

        fs::remove_file(&path).unwrap();
    }

    /// `DupEntry` has no `PartialEq`, so compare the data both forms produce.
    fn shape(entries: Vec<DupEntry>) -> Vec<(String, Vec<String>)> {
        entries
            .into_iter()
            .map(|entry| (entry.class_name, entry.files))
            .collect()
    }

    #[test]
    fn merging_per_archive_matches_one_serial_pass() {
        let shared_a = jar(&[
            ("com/example/Shared.class", FAKE_CLASS),
            ("com/example/OnlyInA.class", FAKE_CLASS),
        ]);
        let shared_b = jar(&[("com/example/Shared.class", FAKE_CLASS)]);
        let text_only = jar(&[("README.txt", FAKE_CLASS)]);
        let nested = jar(&[("com/example/Shared.class", FAKE_CLASS)]);
        let outer = jar(&[
            ("com/example/Outer.class", FAKE_CLASS),
            ("META-INF/jarjar/inner.jar", &nested),
        ]);

        let inputs = [
            ("a.jar", shared_a.as_slice()),
            ("b.jar", shared_b.as_slice()),
            ("text.jar", text_only.as_slice()),
            ("outer.jar", outer.as_slice()),
            ("a.jar", shared_a.as_slice()),
        ];

        let serial = shape(find_duplicates_buffers(&inputs).unwrap());
        assert!(
            serial.iter().any(|(class_name, files)| {
                class_name == "com/example/Shared.class" && files.len() == 3
            }),
            "the corpus must produce a shared class: {serial:?}"
        );

        let mut merged = ClassIndex::default();
        for (label, bytes) in inputs {
            let mut one = ClassIndex::default();
            one.add_buffer(label, bytes).unwrap();
            merged.merge(one);
        }

        assert_eq!(shape(merged.into_duplicates()), serial);
    }
}
