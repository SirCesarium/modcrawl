//! The `filter` command.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args as ClapArgs;
use serde::Serialize;
use serde_json::to_string_pretty;

use crate::cmd::{ScanArgs, Source, collect_sources, glob_match, map_parallel};
use crate::core::detect_mod_type::ModType;
use crate::core::graph::{DependencyGraph, GraphBuilder, JarFeatures, ModNode};
use crate::core::side::Side;
use crate::error::{Error, Result};
use crate::ui;

#[cfg(feature = "classfile")]
use crate::core::classfile;

const LOADER_IDS: [&str; 10] = [
    "fabric",
    "quilt",
    "forge",
    "forge_legacy",
    "neoforge",
    "bukkit",
    "paper",
    "bungee",
    "velocity",
    "unknown",
];

const SIDE_IDS: [&str; 4] = ["client", "server", "both", "unknown"];

/// Arguments for the `filter` command.
#[derive(ClapArgs)]
#[allow(clippy::struct_excessive_bools)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Keep only JARs whose detected loader is one of these (repeatable)
    #[arg(long, value_name = "LOADER", value_parser = LOADER_IDS)]
    pub loader: Vec<String>,

    /// Keep only JARs classified as one of these sides (repeatable)
    #[arg(long, value_name = "SIDE", value_parser = SIDE_IDS)]
    pub side: Vec<String>,

    /// Keep JARs that declare this mod or plugin id (repeatable)
    #[arg(long, value_name = "ID")]
    pub id: Vec<String>,

    /// Keep JARs with an author whose name contains this text (repeatable)
    #[arg(long, value_name = "TEXT")]
    pub author: Vec<String>,

    /// Keep JARs that contain an archive entry matching this glob (repeatable)
    #[arg(long, value_name = "GLOB")]
    pub entry: Vec<String>,

    /// Keep JARs that ship a mixin configuration
    #[arg(long)]
    pub has_mixins: bool,

    /// Keep JARs that embed another JAR
    #[arg(long, visible_alias = "has-jar-in-jar")]
    pub has_jij: bool,

    /// Keep JARs that ship a `data/` payload
    #[arg(long)]
    pub has_datapack: bool,

    /// Keep JARs that ship an `assets/` payload
    #[arg(long)]
    pub has_resourcepack: bool,

    /// Keep JARs that ship or declare an access widener
    #[arg(long)]
    pub has_access_widener: bool,

    /// Keep JARs that declare `META-INF/services` providers
    #[arg(long)]
    pub has_services: bool,

    /// Keep JARs that ship native libraries
    #[arg(long)]
    pub has_native: bool,

    /// Keep JARs that depend on this mod id (repeatable)
    #[arg(long, value_name = "ID")]
    pub depends_on: Vec<String>,

    /// Keep JARs that this mod id depends on (repeatable)
    #[arg(long, value_name = "ID")]
    pub dependency_of: Vec<String>,

    /// Follow dependency chains in the direction the other flags use
    #[arg(long)]
    pub transitive: bool,

    /// Keep JARs that would be orphaned if this mod id were removed (repeatable)
    #[arg(long, value_name = "ID")]
    pub orphans_of: Vec<String>,

    /// Include the orphan target itself in `--orphans-of` results
    #[arg(long)]
    pub include_target: bool,

    /// Count optional, recommended, and suggested dependencies as edges
    #[arg(long)]
    pub include_optional: bool,

    /// Keep JARs with required dependencies that the scanned set does not provide
    #[arg(long)]
    pub missing_deps: bool,

    /// Keep both sides of a declared incompatibility
    #[arg(long)]
    pub incompatible: bool,

    /// Keep JARs that declare an id shared with another JAR of the same loader
    #[arg(long)]
    pub duplicate_id: bool,

    /// Keep JARs that share a mixin target with another JAR
    #[cfg(feature = "classfile")]
    #[arg(long)]
    pub mixin_overlap: bool,

    /// Output matches as JSON
    #[arg(short, long, conflicts_with_all = ["paths", "print0", "exec"])]
    pub json: bool,

    /// Print only the matched paths, one per line
    #[arg(long, conflicts_with_all = ["json", "exec"])]
    pub paths: bool,

    /// Separate printed paths with NUL instead of newline
    #[arg(short = '0', long, conflicts_with_all = ["json", "exec"])]
    pub print0: bool,

    /// Run a command once per matched JAR; `{}` is replaced by the path.
    ///
    /// Everything after `--exec` is the command, so put paths and filters
    /// before it.
    #[arg(
        long,
        value_name = "COMMAND",
        num_args = 1..,
        allow_hyphen_values = true,
        conflicts_with_all = ["json", "paths", "print0"]
    )]
    pub exec: Vec<String>,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// One matched JAR in the JSON output.
#[derive(Serialize)]
struct Entry {
    file: String,
    #[serde(rename = "type")]
    mod_type: ModType,
    side: Side,
    ids: Vec<String>,
    matches: Vec<MatchReason>,
}

/// Why a JAR matched a predicate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct MatchReason {
    kind: &'static str,
    value: String,
}

/// A matched JAR: its report, plus the path the other output modes act on.
struct Match {
    entry: Entry,
    path: PathBuf,
}

/// A node selected by every active predicate.
struct Selected {
    index: usize,
    reasons: Vec<MatchReason>,
}

/// Run the `filter` command.
///
/// # Errors
///
/// Returns an error if a directory or the piped path list cannot be read, a
/// JSON document cannot be serialized, or writing to standard output fails.
pub fn run(args: &Args) -> Result<()> {
    validate(args)?;

    let sources = collect_sources(&args.path, &args.scan.options())?;

    if sources
        .iter()
        .any(|source| matches!(source, Source::Archive(_)))
    {
        return Err(Error::Usage(String::from(
            "filter needs JAR paths; it cannot select from a piped archive",
        )));
    }

    let include_entries = !args.entry.is_empty();
    let nodes = map_parallel(&sources, |source| match source {
        Source::Path(path) => GraphBuilder::node_from_path(path, include_entries),
        Source::Archive(_) => Err(Error::Usage(String::from(
            "filter needs JAR paths; it cannot select from a piped archive",
        ))),
    });

    let mut builder = GraphBuilder::new();
    builder.include_entries(include_entries);

    let mut failed = false;
    let mut node_paths = Vec::new();

    for (source, node) in sources.iter().zip(nodes) {
        let Source::Path(path) = source else {
            continue;
        };

        match node {
            Ok(node) => {
                builder.push(node);
                node_paths.push(path.clone());
            }
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
            }
        }
    }

    let graph = builder.build();
    ensure_known_ids(&graph, args)?;

    #[cfg(feature = "classfile")]
    let mixin_overlaps = if args.mixin_overlap {
        collect_mixin_overlaps(&graph, &node_paths, &mut failed)
    } else {
        BTreeMap::new()
    };

    #[cfg(not(feature = "classfile"))]
    let mixin_overlaps = BTreeMap::new();

    let matches: Vec<Match> = select(&graph, args, &mixin_overlaps)
        .into_iter()
        .map(|selected| {
            let node = &graph.nodes()[selected.index];

            Match {
                entry: Entry {
                    file: node.file.clone(),
                    mod_type: node.loader.clone(),
                    side: node.side,
                    ids: declared_ids(node),
                    matches: selected.reasons,
                },
                path: node_paths[selected.index].clone(),
            }
        })
        .collect();

    if args.json {
        let entries: Vec<&Entry> = matches.iter().map(|matched| &matched.entry).collect();
        println!("{}", to_string_pretty(&entries)?);
    } else if args.print0 || args.paths {
        write_paths(&matches, args.print0)?;
    } else if !args.exec.is_empty() {
        failed |= run_commands(&matches, &args.exec);
    } else if matches.is_empty() {
        ui::no_results("no JAR matched");
    } else {
        let rows: Vec<_> = matches
            .iter()
            .map(|matched| {
                (
                    matched.entry.file.clone(),
                    matched.entry.mod_type.clone(),
                    matched.entry.side,
                    matched
                        .entry
                        .matches
                        .iter()
                        .map(MatchReason::label)
                        .collect(),
                )
            })
            .collect();

        ui::render_filter(&rows);
    }

    if failed {
        return Err(Error::Failed);
    }

    Ok(())
}

/// Reject flag combinations that cannot produce a meaningful answer.
fn validate(args: &Args) -> Result<()> {
    if args.transitive
        && args.depends_on.is_empty()
        && args.dependency_of.is_empty()
        && args.orphans_of.is_empty()
    {
        return Err(Error::Usage(String::from(
            "--transitive needs --depends-on, --dependency-of, or --orphans-of",
        )));
    }

    if args.include_target && args.orphans_of.is_empty() {
        return Err(Error::Usage(String::from(
            "--include-target needs --orphans-of",
        )));
    }

    Ok(())
}

/// Fail when a dependency query names an id the scanned set does not contain.
fn ensure_known_ids(graph: &DependencyGraph, args: &Args) -> Result<()> {
    for id in args.dependency_of.iter().chain(&args.orphans_of) {
        if graph.providers(id).is_empty() {
            return Err(Error::Usage(format!(
                "mod id \"{id}\" is not in the scanned set"
            )));
        }
    }

    Ok(())
}

/// Apply every active predicate and keep the reasons each match accumulated.
fn select(
    graph: &DependencyGraph,
    args: &Args,
    mixin_overlaps: &BTreeMap<usize, BTreeSet<String>>,
) -> Vec<Selected> {
    let mut selector = Selector::new(graph.nodes().len());

    apply_loader_and_side(graph, args, &mut selector);
    apply_identity(graph, args, &mut selector);
    apply_features(graph, args, &mut selector);
    apply_dependencies(graph, args, &mut selector);
    apply_findings(graph, args, &mut selector);

    #[cfg(feature = "classfile")]
    if args.mixin_overlap {
        let mut selected = BTreeSet::new();

        for (&index, targets) in mixin_overlaps {
            selected.insert(index);

            for target in targets {
                selector.reason(index, "mixin_overlap", target.clone());
            }
        }

        selector.apply(&selected);
    }

    selector.finish()
}

fn apply_loader_and_side(graph: &DependencyGraph, args: &Args, selector: &mut Selector) {
    if !args.loader.is_empty() {
        let selected = graph
            .nodes()
            .iter()
            .enumerate()
            .filter(|(_, node)| args.loader.iter().any(|loader| loader == node.loader.id()))
            .map(|(index, _)| index)
            .collect();

        selector.apply(&selected);
    }

    if !args.side.is_empty() {
        let sides: Vec<Side> = args.side.iter().map(|value| parse_side(value)).collect();
        let selected = graph
            .nodes()
            .iter()
            .enumerate()
            .filter(|(_, node)| sides.contains(&node.side))
            .map(|(index, _)| index)
            .collect();

        selector.apply(&selected);
    }
}

fn apply_identity(graph: &DependencyGraph, args: &Args, selector: &mut Selector) {
    if !args.id.is_empty() {
        let mut selected = BTreeSet::new();

        for id in &args.id {
            for &index in graph.declarers(id) {
                selected.insert(index);
                selector.reason(index, "id", id.clone());
            }
        }

        selector.apply(&selected);
    }

    if !args.author.is_empty() {
        let mut selected = BTreeSet::new();

        for (index, node) in graph.nodes().iter().enumerate() {
            for entry in &node.mods {
                for author in &entry.authors {
                    for query in &args.author {
                        if author.to_lowercase().contains(&query.to_lowercase()) {
                            selected.insert(index);
                            selector.reason(index, "author", author.clone());
                        }
                    }
                }
            }
        }

        selector.apply(&selected);
    }

    if !args.entry.is_empty() {
        let mut selected = BTreeSet::new();

        for (index, node) in graph.nodes().iter().enumerate() {
            for pattern in &args.entry {
                if node.entries.iter().any(|entry| glob_match(pattern, entry)) {
                    selected.insert(index);
                    selector.reason(index, "entry", pattern.clone());
                }
            }
        }

        selector.apply(&selected);
    }
}

fn apply_features(graph: &DependencyGraph, args: &Args, selector: &mut Selector) {
    feature(
        graph,
        selector,
        args.has_mixins,
        "has_mixins",
        "mixins",
        |features| features.mixins,
    );
    feature(
        graph,
        selector,
        args.has_jij,
        "has_jij",
        "jar-in-jar",
        |features| features.jar_in_jar,
    );
    feature(
        graph,
        selector,
        args.has_datapack,
        "has_datapack",
        "data/",
        |features| features.datapack,
    );
    feature(
        graph,
        selector,
        args.has_resourcepack,
        "has_resourcepack",
        "assets/",
        |features| features.resourcepack,
    );
    feature(
        graph,
        selector,
        args.has_access_widener,
        "has_access_widener",
        "access widener",
        |features| features.access_widener,
    );
    feature(
        graph,
        selector,
        args.has_services,
        "has_services",
        "META-INF/services",
        |features| features.services,
    );
    feature(
        graph,
        selector,
        args.has_native,
        "has_native",
        "native library",
        |features| features.native,
    );
}

fn feature<F>(
    graph: &DependencyGraph,
    selector: &mut Selector,
    enabled: bool,
    kind: &'static str,
    label: &'static str,
    predicate: F,
) where
    F: Fn(&JarFeatures) -> bool,
{
    if !enabled {
        return;
    }

    let mut selected = BTreeSet::new();

    for (index, node) in graph.nodes().iter().enumerate() {
        if predicate(&node.features) {
            selected.insert(index);
            selector.reason(index, kind, label);
        }
    }

    selector.apply(&selected);
}

fn apply_dependencies(graph: &DependencyGraph, args: &Args, selector: &mut Selector) {
    if !args.depends_on.is_empty() {
        let mut selected = BTreeSet::new();

        for id in &args.depends_on {
            let nodes = if args.transitive {
                graph.transitive_dependents_of(id, args.include_optional)
            } else {
                graph.dependents_of(id, args.include_optional)
            };

            for index in nodes {
                selected.insert(index);
                selector.reason(index, "depends_on", id.clone());
            }
        }

        selector.apply(&selected);
    }

    if !args.dependency_of.is_empty() {
        let mut selected = BTreeSet::new();

        for id in &args.dependency_of {
            let nodes = if args.transitive {
                graph.transitive_dependencies_of(id, args.include_optional)
            } else {
                graph.dependencies_of(id, args.include_optional)
            };

            for index in nodes {
                selected.insert(index);
                selector.reason(index, "dependency_of", id.clone());
            }
        }

        selector.apply(&selected);
    }

    if !args.orphans_of.is_empty() {
        let mut selected = BTreeSet::new();

        for id in &args.orphans_of {
            for index in graph.orphans_if_removed(id, args.include_optional) {
                selected.insert(index);
                selector.reason(index, "orphan_of", id.clone());
            }

            if args.include_target {
                for &index in graph.providers(id) {
                    selected.insert(index);
                    selector.reason(index, "orphan_target", id.clone());
                }
            }
        }

        selector.apply(&selected);
    }
}

fn apply_findings(graph: &DependencyGraph, args: &Args, selector: &mut Selector) {
    let positions = node_positions(graph);

    if args.missing_deps {
        let mut selected = BTreeSet::new();
        let mut missing: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

        let findings = graph.missing_dependencies();
        for dependency in &findings {
            missing
                .entry(dependency.file.as_str())
                .or_default()
                .push(dependency.id.as_str());
        }

        for (file, ids) in missing {
            for &index in positions.get(file).into_iter().flatten() {
                selected.insert(index);

                for id in &ids {
                    selector.reason(index, "missing_dep", (*id).to_owned());
                }
            }
        }

        selector.apply(&selected);
    }

    if args.incompatible {
        let mut selected = BTreeSet::new();
        let mut grouped: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

        let pairs = graph.incompatibilities();
        for pair in &pairs {
            grouped
                .entry(pair.file.as_str())
                .or_default()
                .push(pair.id.as_str());
            grouped
                .entry(pair.target.as_str())
                .or_default()
                .push(pair.id.as_str());
        }

        for (file, ids) in grouped {
            for &index in positions.get(file).into_iter().flatten() {
                selected.insert(index);

                for id in &ids {
                    selector.reason(index, "incompatible", (*id).to_owned());
                }
            }
        }

        selector.apply(&selected);
    }

    if args.duplicate_id {
        let mut selected = BTreeSet::new();

        for duplicate in &graph.duplicate_ids() {
            for file in &duplicate.files {
                for &index in positions.get(file.as_str()).into_iter().flatten() {
                    selected.insert(index);
                    selector.reason(index, "duplicate_id", duplicate.id.clone());
                }
            }
        }

        selector.apply(&selected);
    }
}

fn node_positions(graph: &DependencyGraph) -> BTreeMap<&str, Vec<usize>> {
    let mut positions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();

    for (index, node) in graph.nodes().iter().enumerate() {
        positions.entry(node.file.as_str()).or_default().push(index);
    }

    positions
}

#[cfg(feature = "classfile")]
fn collect_mixin_overlaps(
    graph: &DependencyGraph,
    paths: &[PathBuf],
    failed: &mut bool,
) -> BTreeMap<usize, BTreeSet<String>> {
    let scans = map_parallel(paths, |path| classfile::scan_mixins(path));
    let mut labelled = Vec::new();

    for (index, (path, scan)) in paths.iter().zip(scans).enumerate() {
        match scan {
            Ok(scan) => {
                for entry in scan.items {
                    labelled.push((graph.nodes()[index].file.clone(), entry));
                }
            }
            Err(e) => {
                ui::file_error(&path.display().to_string(), &e);
                *failed = true;
            }
        }
    }

    let positions = node_positions(graph);
    let mut overlaps: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();

    for overlap in classfile::group_mixin_overlaps(&labelled) {
        for contributor in &overlap.mixins {
            for &index in positions
                .get(contributor.jar.as_str())
                .into_iter()
                .flatten()
            {
                overlaps
                    .entry(index)
                    .or_default()
                    .insert(overlap.target.clone());
            }
        }
    }

    overlaps
}

impl MatchReason {
    fn label(&self) -> String {
        format!("{}={}", self.kind, self.value)
    }
}

fn declared_ids(node: &ModNode) -> Vec<String> {
    let mut ids = Vec::new();

    for entry in &node.mods {
        if !ids.contains(&entry.id) {
            ids.push(entry.id.clone());
        }
    }

    ids
}

/// Applies predicates by intersection and remembers why each node matched.
struct Selector {
    selected: BTreeSet<usize>,
    reasons: BTreeMap<usize, BTreeSet<MatchReason>>,
}

impl Selector {
    fn new(node_count: usize) -> Self {
        Self {
            selected: (0..node_count).collect(),
            reasons: BTreeMap::new(),
        }
    }

    fn apply(&mut self, predicate: &BTreeSet<usize>) {
        self.selected.retain(|index| predicate.contains(index));
    }

    fn reason(&mut self, index: usize, kind: &'static str, value: impl Into<String>) {
        self.reasons.entry(index).or_default().insert(MatchReason {
            kind,
            value: value.into(),
        });
    }

    fn finish(self) -> Vec<Selected> {
        self.selected
            .into_iter()
            .map(|index| Selected {
                index,
                reasons: self
                    .reasons
                    .get(&index)
                    .map(|reasons| reasons.iter().cloned().collect())
                    .unwrap_or_default(),
            })
            .collect()
    }
}

/// Map a validated side id to its enum value.
fn parse_side(value: &str) -> Side {
    match value {
        "client" => Side::Client,
        "server" => Side::Server,
        "both" => Side::Both,
        _ => Side::Unknown,
    }
}

/// Write one path per record, optionally NUL-terminated for `xargs -0`.
fn write_paths(matches: &[Match], nul: bool) -> Result<()> {
    let mut stdout = io::stdout().lock();

    for matched in matches {
        stdout.write_all(matched.path.to_string_lossy().as_bytes())?;
        stdout.write_all(if nul { b"\0" } else { b"\n" })?;
    }

    Ok(())
}

/// Run the command template once per match. Returns whether any run failed.
fn run_commands(matches: &[Match], template: &[String]) -> bool {
    let Some(program) = template.first() else {
        return false;
    };

    let mut failed = false;
    for matched in matches {
        if let Err(e) = run_command(program, &template[1..], &matched.path) {
            ui::file_error(&matched.path.display().to_string(), &e);
            failed = true;
        }
    }

    failed
}

/// Run one command, substituting `{}` in each argument with `path`.
///
/// Without a `{}` placeholder the path is appended as the last argument.
fn run_command(program: &str, template: &[String], path: &Path) -> io::Result<()> {
    let path_text = path.to_string_lossy();
    let args = command_args(template, &path_text);

    let status = Command::new(program).args(args).status()?;
    if status.success() {
        return Ok(());
    }

    Err(io::Error::other(format!("{program} exited with {status}")))
}

/// Expand a command template for `path`.
fn command_args(template: &[String], path: &str) -> Vec<String> {
    let has_placeholder = template.iter().any(|arg| arg.contains("{}"));
    let mut args: Vec<String> = template.iter().map(|arg| arg.replace("{}", path)).collect();

    if !has_placeholder {
        args.push(path.to_owned());
    }

    args
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parse_side_covers_every_valid_id() {
        assert_eq!(parse_side("client"), Side::Client);
        assert_eq!(parse_side("server"), Side::Server);
        assert_eq!(parse_side("both"), Side::Both);
        assert_eq!(parse_side("unknown"), Side::Unknown);
    }

    #[test]
    fn command_args_replace_every_placeholder() {
        let template = vec![
            String::from("-v"),
            String::from("--"),
            String::from("{}"),
            String::from("{}.disabled"),
        ];

        assert_eq!(
            command_args(&template, "mods/a.jar"),
            ["-v", "--", "mods/a.jar", "mods/a.jar.disabled"]
        );
    }

    #[test]
    fn command_args_append_the_path_without_a_placeholder() {
        let template = vec![String::from("-v"), String::from("mods/a.jar")];

        assert_eq!(
            command_args(&template, "mods/a.jar"),
            ["-v", "mods/a.jar", "mods/a.jar"]
        );
    }

    #[test]
    fn selector_intersects_predicates_and_keeps_reasons() {
        let mut selector = Selector::new(3);
        selector.apply(&[0, 1].into_iter().collect());
        selector.reason(0, "id", "a");
        selector.reason(1, "id", "b");
        selector.apply(&[0, 2].into_iter().collect());
        selector.reason(0, "author", "Alice");

        let selected = selector.finish();

        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].index, 0);
        assert_eq!(selected[0].reasons.len(), 2);
    }
}
