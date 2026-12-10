//! Incremental construction of a [`DependencyGraph`].

use std::io::{Cursor, Read, Seek};
use std::path::Path;

use zipcrawl::ZipManager;

use super::DependencyGraph;
use super::types::{JarFeatures, ModNode};
use crate::core::dep::analyze_impl;
use crate::core::detect_mod_type::ModType;
use crate::core::embedded::visit_embedded;
use crate::core::identify::identify_impl;
use crate::core::metadata::read_metadata_impl;
use crate::core::side::{Side, is_mixin_config, side_from_metadata};
use crate::error::Result;

/// Builds a [`DependencyGraph`] one JAR at a time.
///
/// A broken archive fails that call and leaves the nodes added so far intact,
/// so a caller can report the file and keep scanning the rest of the directory.
#[derive(Debug, Default)]
pub struct GraphBuilder {
    nodes: Vec<ModNode>,
    include_entries: bool,
}

impl GraphBuilder {
    /// Creates an empty builder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep the outer entry names of every JAR for `--entry`-style lookups.
    ///
    /// Off by default: the names are only needed when a caller searches the
    /// archive contents.
    pub fn include_entries(&mut self, include: bool) {
        self.include_entries = include;
    }

    /// Adds a JAR from disk.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, is not a valid ZIP archive,
    /// or its metadata cannot be parsed.
    pub fn add_path(&mut self, path: &Path) -> Result<()> {
        let node = Self::node_from_path(path, self.include_entries)?;
        self.nodes.push(node);

        Ok(())
    }

    /// Build the node for a JAR on disk without touching the builder.
    ///
    /// Callers that analyze JARs in parallel use this together with
    /// [`Self::push`], then append the nodes in their original order.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, is not a valid ZIP archive,
    /// or its metadata cannot be parsed.
    pub(crate) fn node_from_path(path: &Path, include_entries: bool) -> Result<ModNode> {
        let mut manager = ZipManager::new(path)?;

        build_node(&path.display().to_string(), &mut manager, include_entries)
    }

    /// Append a node built by [`Self::node_from_path`].
    pub(crate) fn push(&mut self, node: ModNode) {
        self.nodes.push(node);
    }

    /// Adds an in-memory JAR under `label`.
    ///
    /// # Errors
    ///
    /// Returns an error if the buffer is not a valid ZIP archive or its
    /// metadata cannot be parsed.
    pub fn add_buffer(&mut self, label: &str, bytes: &[u8]) -> Result<()> {
        let mut cursor = Cursor::new(bytes);
        let mut manager = ZipManager::from_reader(&mut cursor)?;

        let node = build_node(label, &mut manager, self.include_entries)?;
        self.nodes.push(node);

        Ok(())
    }

    /// Consumes the builder and resolves the identifiers its nodes declare.
    #[must_use]
    pub fn build(self) -> DependencyGraph {
        DependencyGraph::new(self.nodes)
    }
}

/// Analyze one archive into the node the graph is built from.
fn build_node<R: Read + Seek>(
    label: &str,
    manager: &mut ZipManager<R>,
    include_entries: bool,
) -> Result<ModNode> {
    let names: Vec<String> = manager
        .entries()?
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.name.clone())
        .collect();

    let loader = identify_impl(manager)?;
    let (mods, side, metadata) = if loader == ModType::Unknown {
        (Vec::new(), Side::Unknown, None)
    } else {
        let metadata = read_metadata_impl(manager)?;
        let side = side_from_metadata(manager, &metadata)?;
        let mods = metadata.entries();

        (mods, side, Some(metadata))
    };

    let report = analyze_impl(manager, false)?;
    let mut features =
        JarFeatures::from_entries(names.iter().map(String::as_str), metadata.as_ref());
    features.mixins |= embedded_has_mixins(manager)?;

    Ok(ModNode {
        file: label.to_owned(),
        loader,
        side,
        mods,
        dependencies: report.dependencies,
        features,
        entries: if include_entries { names } else { Vec::new() },
    })
}

/// Whether an embedded JAR carries a mixin configuration of its own.
///
/// The loader accepts a mixin config shipped inside a bundled JAR, so feature
/// detection has to look past the outer archive.
fn embedded_has_mixins<R: Read + Seek>(manager: &mut ZipManager<R>) -> Result<bool> {
    let mut found = false;

    visit_embedded(manager, |_path, nested| {
        found |= nested
            .entries()?
            .iter()
            .any(|entry| !entry.is_dir && is_mixin_config(&entry.name));

        Ok(())
    })?;

    Ok(found)
}
