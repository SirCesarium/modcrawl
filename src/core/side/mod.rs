//! Client/server side classification for mods and plugins.
//!
//! [`classify`] answers what the loader metadata declares. [`side`] and
//! [`side_report`] go further and read the archive, because loaders default to
//! `both` and only the shipped mixin sections or the bytecode prove that a mod
//! cannot run on a dedicated server.

use std::fmt;
use std::io::{Read, Seek};
use std::path::Path;

use serde::Serialize;
use zipcrawl::ZipManager;

#[cfg(feature = "classfile")]
use crate::core::classfile::scan_mod_side;
use crate::core::detect_mod_type::ModType;
use crate::core::identify::identify_impl;
use crate::core::metadata::{ModMetadata, read_metadata_impl};
use crate::error::Result;

mod archive;
mod entrypoint;
mod metadata;
mod mixins;

#[cfg(test)]
mod testing;

use archive::{merge_secondary_side, refine_both_side, secondary_metadata_side};
use mixins::mixin_counts;

pub use metadata::classify;
pub(crate) use mixins::is_mixin_config;

/// Where a mod or plugin is meant to run.
///
/// [`Side::Unknown`] is used when the metadata does not state a side. It is
/// different from [`Side::Both`], which is an explicit declaration that the
/// mod runs on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Side {
    /// Runs only on the client.
    Client,
    /// Runs only on the server.
    Server,
    /// Runs on both sides.
    Both,
    /// The metadata does not state a side.
    Unknown,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Client => "client",
            Self::Server => "server",
            Self::Both => "both",
            Self::Unknown => "unknown",
        };

        f.write_str(label)
    }
}

/// Classification report containing the detected mod/plugin type and its side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SideReport {
    /// Detected mod or plugin type. Kept for Rust callers; only the side is
    /// serialized, because side output carries the side alone.
    #[serde(skip_serializing)]
    pub mod_type: ModType,
    /// Classified side.
    pub side: Side,
}

impl SideReport {
    /// Creates a report for `mod_type` and `side`.
    #[must_use]
    pub fn new(mod_type: ModType, side: Side) -> Self {
        Self { mod_type, side }
    }
}

/// Classify the side and mod type from a JAR file on disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_report(path: &Path) -> Result<SideReport> {
    let mut mng = ZipManager::new(path)?;
    side_report_impl(&mut mng)
}

/// Classify the side and mod type from a ZIP archive read via a `Read + Seek` impl.
///
/// # Errors
///
/// Returns an error if the data cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_report_reader<R: Read + Seek>(reader: &mut R) -> Result<SideReport> {
    let mut mng = ZipManager::from_reader(reader)?;
    side_report_impl(&mut mng)
}

/// Classify where a mod or plugin runs from a JAR file on disk.
///
/// # Errors
///
/// Returns an error if the file cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side(path: &Path) -> Result<Side> {
    side_report(path).map(|r| r.side)
}

/// Classify where a mod or plugin runs from a ZIP archive read via a `Read + Seek` impl.
///
/// # Errors
///
/// Returns an error if the data cannot be read, is not a valid ZIP archive,
/// or contains malformed metadata.
pub fn side_reader<R: Read + Seek>(reader: &mut R) -> Result<Side> {
    side_report_reader(reader).map(|r| r.side)
}

fn side_report_impl<R: Read + Seek>(mng: &mut ZipManager<R>) -> Result<SideReport> {
    let mod_type = identify_impl(mng)?;
    if mod_type == ModType::Unknown {
        return Ok(SideReport {
            mod_type: ModType::Unknown,
            side: Side::Unknown,
        });
    }

    let metadata = read_metadata_impl(mng)?;
    let side = side_from_metadata(mng, &metadata)?;

    Ok(SideReport { mod_type, side })
}

/// Classify the side of already-parsed metadata against the archive that
/// carries it.
///
/// Metadata alone cannot see mixin sections or bytecode annotations, so the
/// archive is still consulted. The caller must have opened it already.
pub(crate) fn side_from_metadata<R: Read + Seek>(
    mng: &mut ZipManager<R>,
    metadata: &ModMetadata,
) -> Result<Side> {
    let side = match classify(metadata) {
        Side::Unknown => {
            // Fallback 1: mixin config sections.
            match mixin_counts(mng)?.side() {
                Side::Unknown => {
                    // Fallback 2: bytecode @Mod/@OnlyIn annotations (Forge / NeoForge).
                    #[cfg(feature = "classfile")]
                    {
                        scan_mod_side(mng)?.unwrap_or(Side::Unknown)
                    }
                    #[cfg(not(feature = "classfile"))]
                    Side::Unknown
                }
                side => side,
            }
        }
        side => side,
    };

    // A JAR may ship metadata for two loaders (e.g. `fabric.mod.json` and a
    // NeoForge `mods.toml`). `identify` picks one, so the other loader's
    // declaration is folded back in here.
    let side = merge_secondary_side(side, secondary_metadata_side(mng));
    refine_both_side(mng, metadata, side)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn side_display_is_lowercase() {
        assert_eq!(Side::Client.to_string(), "client");
        assert_eq!(Side::Server.to_string(), "server");
        assert_eq!(Side::Both.to_string(), "both");
        assert_eq!(Side::Unknown.to_string(), "unknown");
    }
}
