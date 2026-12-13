//! The `dupes` command.

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::{json, to_string_pretty};

use crate::cmd::{PageArgs, ScanArgs, collect_sources, map_parallel};
use crate::core::classfile::{ClassIndex, ConflictEntry, group_conflicts};
use crate::error::{Error, Result};
use crate::ui;

/// Rows per page before a duplicate table is split.
const PER_PAGE: usize = 25;

/// Arguments for the `dupes` command.
#[derive(ClapArgs)]
#[allow(clippy::struct_excessive_bools)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Group duplicates by class instead of by file pair.
    #[arg(
        short = 'b',
        long,
        help = "Group duplicates by class instead of by file pair"
    )]
    pub by_class: bool,

    /// Show only a count of duplicate classes.
    #[arg(
        short = 'c',
        long,
        help = "Show only a count of duplicate classes instead of the full listing"
    )]
    pub count: bool,

    /// Output as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output as JSON instead of human-readable text"
    )]
    pub json: bool,

    /// Also list duplicates whose copies match in size and CRC32.
    #[arg(
        short = 'a',
        long,
        help = "Also list duplicates whose copies match in size and CRC32"
    )]
    pub all: bool,

    /// Paging options for long text output.
    #[command(flatten)]
    pub page: PageArgs,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `dupes` command.
///
/// # Errors
///
/// Returns an error if any JAR cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;

    let mut paths = Vec::with_capacity(sources.len());
    for source in &sources {
        match source.as_path() {
            Some(path) => paths.push(path),
            None => {
                return Err(Error::Usage(String::from(
                    "dupes compares several JARs: pass their paths, or pipe a list of paths",
                )));
            }
        }
    }

    let indexes = map_parallel(&paths, |path| {
        let mut index = ClassIndex::default();
        index.add_path(path).map(|()| index)
    });

    let mut index = ClassIndex::default();
    let mut failed = false;

    for (path, result) in paths.iter().zip(indexes) {
        match result {
            Ok(one) => index.merge(one),
            Err(e) => {
                ui::file_error(&path.display().to_string(), &e);
                failed = true;
            }
        }
    }

    let entries = index.into_duplicates();
    let differing = entries.iter().filter(|entry| entry.differs).count();

    if args.json && args.count {
        let total_files: usize = entries
            .iter()
            .flat_map(|e| &e.files)
            .collect::<BTreeSet<_>>()
            .len();
        println!(
            "{}",
            json!({
                "total_duplicate_classes": entries.len(),
                "differing_classes": differing,
                "total_files_with_dupes": total_files,
            })
        );
    } else if args.json && args.by_class {
        println!("{}", to_string_pretty(&entries)?);
    } else if args.json {
        println!("{}", to_string_pretty(&group_conflicts(&entries))?);
    } else if args.count {
        let total_files: usize = entries
            .iter()
            .flat_map(|e| &e.files)
            .collect::<BTreeSet<_>>()
            .len();
        let classes = if entries.len() == 1 {
            "class"
        } else {
            "classes"
        };
        println!(
            "Found {} duplicate {} ({} with different bytes) across {} JAR files.",
            entries.len(),
            classes,
            differing,
            total_files
        );
    } else if entries.is_empty() {
        if !failed {
            ui::no_results("No duplicate classes found.");
        }
    } else if args.by_class {
        let rows = entries
            .iter()
            .filter(|entry| args.all || entry.differs)
            .count();
        let page = args.page.resolve(rows, PER_PAGE);

        ui::render_dupes(&entries, None, true, args.all, &page);
    } else {
        let mut pairs = group_conflicts(&entries);
        sort_pairs(&mut pairs);

        let rows = pairs
            .iter()
            .filter(|pair| args.all || pair.differing_classes > 0)
            .count();
        let page = args.page.resolve(rows, PER_PAGE);

        ui::render_dupes(&entries, Some(&pairs), false, args.all, &page);
    }

    if failed {
        return Err(Error::Failed);
    }

    Ok(())
}

/// Worst pairs first: most differing classes, then the largest overlap.
fn sort_pairs(pairs: &mut [ConflictEntry]) {
    pairs.sort_by(|a, b| {
        b.differing_classes
            .cmp(&a.differing_classes)
            .then_with(|| b.classes.len().cmp(&a.classes.len()))
            .then_with(|| a.file_a.cmp(&b.file_a))
            .then_with(|| a.file_b.cmp(&b.file_b))
    });
}
