//! Resolve declared mod identities and dependencies across a set of JARs.
//!
//! A node is a JAR, not a mod id: a Forge archive can declare several
//! `[[mods]]` entries, and the loader shares the archive's dependencies. The
//! graph maps every declared id and `provides` alias to the nodes that supply
//! it, then answers dependency, orphan, and conflict questions on that map.
//!
//! Version ranges are stored but not evaluated. Whether a provider satisfies a
//! range is a policy decision for the caller.

mod builder;
mod types;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::core::dep::types::DepKind;

pub use builder::GraphBuilder;
pub use types::{DuplicateId, GraphReport, IncompatiblePair, JarFeatures, MissingDep, ModNode};

/// A resolved view of the mods and dependencies declared by a set of JARs.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DependencyGraph {
    nodes: Vec<ModNode>,
    /// Every declared id and `provides` alias mapped to its provider nodes.
    resolved: BTreeMap<String, Vec<usize>>,
    /// Only ids declared as the entry's own id, not aliases.
    declared: BTreeMap<String, Vec<usize>>,
}

impl DependencyGraph {
    fn new(nodes: Vec<ModNode>) -> Self {
        let mut resolved = BTreeMap::new();
        let mut declared = BTreeMap::new();

        for (index, node) in nodes.iter().enumerate() {
            for entry in &node.mods {
                push_index(&mut declared, &entry.id, index);
                push_index(&mut resolved, &entry.id, index);

                for alias in &entry.provides {
                    push_index(&mut resolved, alias, index);
                }
            }
        }

        Self {
            nodes,
            resolved,
            declared,
        }
    }

    /// Every analyzed JAR, in insertion order.
    #[must_use]
    pub fn nodes(&self) -> &[ModNode] {
        &self.nodes
    }

    /// Nodes that declare or provide `id`.
    #[must_use]
    pub fn providers(&self, id: &str) -> &[usize] {
        self.resolved.get(id).map_or(&[], Vec::as_slice)
    }

    /// Nodes that declare `id` as their own id, ignoring `provides` aliases.
    #[must_use]
    pub fn declarers(&self, id: &str) -> &[usize] {
        self.declared.get(id).map_or(&[], Vec::as_slice)
    }

    /// Nodes that the providers of `id` depend on.
    #[must_use]
    pub fn dependencies_of(&self, id: &str, include_optional: bool) -> Vec<usize> {
        let mut found = BTreeSet::new();

        for &provider in self.providers(id) {
            for dependency in &self.nodes[provider].dependencies {
                if !is_positive(dependency.kind, include_optional) {
                    continue;
                }

                found.extend(self.providers(&dependency.name).iter().copied());
            }
        }

        found.into_iter().collect()
    }

    /// Nodes that declare a dependency on `id`.
    ///
    /// A dependency on a `provides` alias counts when the alias resolves to the
    /// same nodes. An id from outside the graph still matches by name, so
    /// callers can ask about an absent dependency.
    #[must_use]
    pub fn dependents_of(&self, id: &str, include_optional: bool) -> Vec<usize> {
        let targets: BTreeSet<usize> = self.providers(id).iter().copied().collect();

        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                node.dependencies.iter().any(|dependency| {
                    is_positive(dependency.kind, include_optional)
                        && (dependency.name == id
                            || self
                                .providers(&dependency.name)
                                .iter()
                                .any(|provider| targets.contains(provider)))
                })
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// The dependency closure of the providers of `id`.
    ///
    /// The providers themselves are not included unless a cycle reaches them.
    #[must_use]
    pub fn transitive_dependencies_of(&self, id: &str, include_optional: bool) -> Vec<usize> {
        let start: BTreeSet<usize> = self.providers(id).iter().copied().collect();
        let mut found = BTreeSet::new();
        let mut queue: VecDeque<usize> = start.iter().copied().collect();

        while let Some(current) = queue.pop_front() {
            for dependency in &self.nodes[current].dependencies {
                if !is_positive(dependency.kind, include_optional) {
                    continue;
                }

                for &provider in self.providers(&dependency.name) {
                    if start.contains(&provider) || !found.insert(provider) {
                        continue;
                    }

                    queue.push_back(provider);
                }
            }
        }

        found.into_iter().collect()
    }

    /// Every node that depends on `id`, directly or through another dependent.
    ///
    /// The providers of `id` themselves are not included unless a cycle reaches
    /// them.
    #[must_use]
    pub fn transitive_dependents_of(&self, id: &str, include_optional: bool) -> Vec<usize> {
        let start: BTreeSet<usize> = self.providers(id).iter().copied().collect();
        let mut found = BTreeSet::new();
        let mut queue: VecDeque<usize> = start.iter().copied().collect();

        while let Some(current) = queue.pop_front() {
            for (index, node) in self.nodes.iter().enumerate() {
                if start.contains(&index) || found.contains(&index) {
                    continue;
                }

                let depends = node.dependencies.iter().any(|dependency| {
                    is_positive(dependency.kind, include_optional)
                        && self.providers(&dependency.name).contains(&current)
                });

                if depends {
                    found.insert(index);
                    queue.push_back(index);
                }
            }
        }

        found.into_iter().collect()
    }

    /// Nodes that would lose every remaining required dependent if `id` were
    /// removed, including the cascade through their own dependencies.
    ///
    /// A dependency counts only when its kind is positive; ordering-only and
    /// `incompatible` entries are not support. A required entry that also
    /// declares load order still counts.
    #[must_use]
    pub fn orphans_if_removed(&self, id: &str, include_optional: bool) -> Vec<usize> {
        let removed: BTreeSet<usize> = self.providers(id).iter().copied().collect();
        if removed.is_empty() {
            return Vec::new();
        }

        // Removing a node only leaves its own dependencies without a consumer;
        // dependents lose support but are not orphaned by that removal.
        let universe = self.downward_closure(&removed, include_optional);
        let mut orphaned: BTreeSet<usize> = BTreeSet::new();

        loop {
            let mut changed = false;

            for &candidate in &universe {
                if removed.contains(&candidate) || orphaned.contains(&candidate) {
                    continue;
                }

                let still_needed = self
                    .direct_dependents(candidate, include_optional)
                    .iter()
                    .any(|dependent| !removed.contains(dependent) && !orphaned.contains(dependent));

                if !still_needed {
                    orphaned.insert(candidate);
                    changed = true;
                }
            }

            if !changed {
                break;
            }
        }

        orphaned.into_iter().collect()
    }

    /// Required dependencies that no node in the graph provides.
    ///
    /// Platform ids such as `minecraft`, `java`, and `forge` are ignored: they
    /// are supplied by the launcher, not by a JAR in the folder.
    #[must_use]
    pub fn missing_dependencies(&self) -> Vec<MissingDep> {
        let mut missing = Vec::new();

        for node in &self.nodes {
            for dependency in &node.dependencies {
                if dependency.kind != DepKind::Required
                    || is_platform_dependency(&dependency.name)
                    || !self.providers(&dependency.name).is_empty()
                {
                    continue;
                }

                missing.push(MissingDep {
                    file: node.file.clone(),
                    id: dependency.name.clone(),
                    version_range: dependency.version_range.clone(),
                });
            }
        }

        missing.sort_by(|a, b| a.file.cmp(&b.file).then(a.id.cmp(&b.id)));
        missing
    }

    /// Mod ids declared by more than one JAR of the same loader.
    ///
    /// `provides` aliases are not duplicates: an alias is a capability, not an
    /// identity.
    #[must_use]
    pub fn duplicate_ids(&self) -> Vec<DuplicateId> {
        let mut duplicates = Vec::new();

        for (id, indices) in &self.declared {
            let mut by_loader: BTreeMap<&str, Vec<usize>> = BTreeMap::new();

            for &index in indices {
                by_loader
                    .entry(self.nodes[index].loader.id())
                    .or_default()
                    .push(index);
            }

            for (loader, indices) in by_loader {
                if indices.len() < 2 {
                    continue;
                }

                duplicates.push(DuplicateId {
                    id: id.clone(),
                    loader: loader.to_owned(),
                    files: indices
                        .iter()
                        .map(|&index| self.nodes[index].file.clone())
                        .collect(),
                });
            }
        }

        duplicates.sort_by(|a, b| a.id.cmp(&b.id).then(a.loader.cmp(&b.loader)));
        duplicates
    }

    /// Declared `incompatible` dependencies whose target is present.
    #[must_use]
    pub fn incompatibilities(&self) -> Vec<IncompatiblePair> {
        let mut pairs = Vec::new();

        for (index, node) in self.nodes.iter().enumerate() {
            for dependency in &node.dependencies {
                if dependency.kind != DepKind::Incompatible {
                    continue;
                }

                for &target in self.providers(&dependency.name) {
                    if target == index {
                        continue;
                    }

                    pairs.push(IncompatiblePair {
                        file: node.file.clone(),
                        target: self.nodes[target].file.clone(),
                        id: dependency.name.clone(),
                    });
                }
            }
        }

        pairs.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.id.cmp(&b.id))
                .then(a.target.cmp(&b.target))
        });

        pairs
    }

    /// A serializable snapshot of the nodes and every finding.
    #[must_use]
    pub fn report(&self) -> GraphReport {
        GraphReport {
            nodes: self.nodes.clone(),
            missing_dependencies: self.missing_dependencies(),
            duplicate_ids: self.duplicate_ids(),
            incompatibilities: self.incompatibilities(),
        }
    }

    fn downward_closure(&self, roots: &BTreeSet<usize>, include_optional: bool) -> BTreeSet<usize> {
        let mut reached = roots.clone();
        let mut queue: VecDeque<usize> = roots.iter().copied().collect();

        while let Some(current) = queue.pop_front() {
            for dependency in &self.nodes[current].dependencies {
                if !is_positive(dependency.kind, include_optional) {
                    continue;
                }

                for &provider in self.providers(&dependency.name) {
                    if reached.insert(provider) {
                        queue.push_back(provider);
                    }
                }
            }
        }

        reached
    }

    fn direct_dependents(&self, provider: usize, include_optional: bool) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                node.dependencies.iter().any(|dependency| {
                    is_positive(dependency.kind, include_optional)
                        && self.providers(&dependency.name).contains(&provider)
                })
            })
            .map(|(index, _)| index)
            .collect()
    }
}

fn push_index(map: &mut BTreeMap<String, Vec<usize>>, key: &str, index: usize) {
    let indices = map.entry(key.to_owned()).or_default();

    if !indices.contains(&index) {
        indices.push(index);
    }
}

/// Whether a dependency kind expresses a dependency rather than ordering or
/// incompatibility.
fn is_positive(kind: DepKind, include_optional: bool) -> bool {
    match kind {
        DepKind::Required => true,
        DepKind::Optional | DepKind::Recommended | DepKind::Suggested => include_optional,
        _ => false,
    }
}

/// Identifiers supplied by the launcher or platform rather than by a mod.
const PLATFORM_IDS: &[&str] = &[
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "fabric_loader",
    "quilt_loader",
    "quilt-loader",
    "quilt_standard",
    "forge",
    "neoforge",
    "javafml",
    "lowcodefml",
    "bukkit",
    "spigot",
    "paper",
    "paper-api",
    "bungeecord",
    "bungee",
    "velocity",
    "waterfall",
    "purpur",
    "folia",
];

fn is_platform_dependency(id: &str) -> bool {
    PLATFORM_IDS
        .iter()
        .any(|platform| id.eq_ignore_ascii_case(platform))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::dep::types::{DepEntry, LoadOrder, VersionRange};
    use crate::core::detect_mod_type::{ForgeModFormat, ModType};
    use crate::core::metadata::ModEntry;
    use crate::core::side::Side;

    fn node(file: &str, id: &str, deps: &[(&str, DepKind)]) -> ModNode {
        ModNode {
            file: file.to_owned(),
            loader: ModType::Fabric,
            side: Side::Both,
            mods: vec![ModEntry {
                id: id.to_owned(),
                version: Some(String::from("1.0.0")),
                name: None,
                authors: vec![String::from("Tester")],
                provides: Vec::new(),
            }],
            dependencies: deps
                .iter()
                .map(|(name, kind)| DepEntry::new(*name, *kind, VersionRange::parse(None)))
                .collect(),
            features: JarFeatures::default(),
            entries: Vec::new(),
        }
    }

    fn with_alias(mut node: ModNode, alias: &str) -> ModNode {
        node.mods[0].provides.push(alias.to_owned());
        node
    }

    fn files(graph: &DependencyGraph, indices: Vec<usize>) -> Vec<String> {
        indices
            .into_iter()
            .map(|index| graph.nodes()[index].file.clone())
            .collect()
    }

    #[test]
    fn providers_resolve_declared_ids_and_aliases() {
        let graph = DependencyGraph::new(vec![
            with_alias(node("a.jar", "alpha", &[]), "alpha_alias"),
            node("b.jar", "beta", &[]),
        ]);

        assert_eq!(files(&graph, graph.providers("alpha").to_vec()), ["a.jar"]);
        assert_eq!(
            files(&graph, graph.providers("alpha_alias").to_vec()),
            ["a.jar"]
        );
        assert_eq!(files(&graph, graph.declarers("alpha").to_vec()), ["a.jar"]);
        assert_eq!(graph.declarers("alpha_alias"), Vec::<usize>::new());
    }

    #[test]
    fn dependents_resolve_provides_aliases() {
        let graph = DependencyGraph::new(vec![
            with_alias(node("a.jar", "alpha", &[]), "alpha_alias"),
            node("b.jar", "beta", &[("alpha_alias", DepKind::Required)]),
        ]);

        assert_eq!(
            files(&graph, graph.dependents_of("alpha", false)),
            ["b.jar"]
        );
    }

    #[test]
    fn dependencies_and_dependents_follow_the_chain() {
        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[("beta", DepKind::Required)]),
            node("b.jar", "beta", &[("gamma", DepKind::Required)]),
            node("c.jar", "gamma", &[]),
        ]);

        assert_eq!(
            files(&graph, graph.dependencies_of("alpha", false)),
            ["b.jar"]
        );
        assert_eq!(
            files(&graph, graph.dependents_of("gamma", false)),
            ["b.jar"]
        );
        assert_eq!(
            files(&graph, graph.transitive_dependencies_of("alpha", false)),
            ["b.jar", "c.jar"]
        );
        assert_eq!(
            files(&graph, graph.transitive_dependents_of("gamma", false)),
            ["a.jar", "b.jar"]
        );
    }

    #[test]
    fn ordered_required_dependency_stays_a_presence_edge() {
        let mut dependent = node("a.jar", "alpha", &[("beta", DepKind::Required)]);
        dependent.dependencies[0] = dependent.dependencies[0]
            .clone()
            .with_load_order(LoadOrder::Before);

        let mut missing = node("c.jar", "gamma", &[("absent", DepKind::Required)]);
        missing.dependencies[0] = missing.dependencies[0]
            .clone()
            .with_load_order(LoadOrder::After);

        let graph = DependencyGraph::new(vec![dependent, node("b.jar", "beta", &[]), missing]);

        assert_eq!(
            files(&graph, graph.dependencies_of("alpha", false)),
            ["b.jar"]
        );
        assert_eq!(
            files(&graph, graph.orphans_if_removed("alpha", false)),
            ["b.jar"]
        );

        let missing_deps = graph.missing_dependencies();
        assert_eq!(missing_deps.len(), 1);
        assert_eq!(missing_deps[0].id, "absent");
    }

    #[test]
    fn optional_edges_count_only_when_requested() {
        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[("beta", DepKind::Optional)]),
            node("b.jar", "beta", &[]),
        ]);

        assert_eq!(graph.dependencies_of("alpha", false), Vec::<usize>::new());
        assert_eq!(
            files(&graph, graph.dependencies_of("alpha", true)),
            ["b.jar"]
        );
    }

    #[test]
    fn orphans_cascade_down_the_dependency_chain() {
        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[("beta", DepKind::Required)]),
            node("b.jar", "beta", &[("gamma", DepKind::Required)]),
            node("c.jar", "gamma", &[]),
        ]);

        assert_eq!(
            files(&graph, graph.orphans_if_removed("alpha", false)),
            ["b.jar", "c.jar"]
        );
    }

    #[test]
    fn shared_dependency_is_not_orphaned() {
        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[("common", DepKind::Required)]),
            node("b.jar", "beta", &[("common", DepKind::Required)]),
            node("c.jar", "common", &[]),
        ]);

        assert_eq!(
            graph.orphans_if_removed("alpha", false),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn missing_dependencies_skip_platform_and_optional_entries() {
        let graph = DependencyGraph::new(vec![
            node(
                "a.jar",
                "alpha",
                &[
                    ("minecraft", DepKind::Required),
                    ("absent", DepKind::Required),
                    ("optional", DepKind::Optional),
                ],
            ),
            node("b.jar", "beta", &[]),
        ]);

        let missing = graph.missing_dependencies();

        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].file, "a.jar");
        assert_eq!(missing[0].id, "absent");
    }

    #[test]
    fn duplicate_ids_stay_within_one_loader() {
        let mut forge = node("forge.jar", "alpha", &[]);
        forge.loader = ModType::Forge(ForgeModFormat::ModsToml);

        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[]),
            node("b.jar", "alpha", &[]),
            forge,
        ]);

        let duplicates = graph.duplicate_ids();

        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].loader, "fabric");
        assert_eq!(duplicates[0].files, ["a.jar", "b.jar"]);
    }

    #[test]
    fn incompatibilities_report_the_declaring_and_target_files() {
        let graph = DependencyGraph::new(vec![
            node("a.jar", "alpha", &[("beta", DepKind::Incompatible)]),
            node("b.jar", "beta", &[]),
        ]);

        let pairs = graph.incompatibilities();

        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].file, "a.jar");
        assert_eq!(pairs[0].target, "b.jar");
        assert_eq!(pairs[0].id, "beta");
    }
}
