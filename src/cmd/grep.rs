//! The `grep` command.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{ScanArgs, Source, collect_sources, map_parallel};
use crate::core::classfile;
use crate::error::{Error, Result};
use crate::ui;

/// Arguments for the `grep` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Text to search for in class-file constant pools.
    pub pattern: String,

    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Only print class file names that contain matches.
    #[arg(
        short = 'q',
        long,
        help = "Only print class file names that contain matches"
    )]
    pub quiet: bool,

    /// Output as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output as JSON instead of human-readable text"
    )]
    pub json: bool,

    /// Show at most N matches per JAR; `--json` still returns every match.
    #[arg(
        long,
        value_name = "N",
        help = "Show at most N matches per JAR; --json still returns every match"
    )]
    pub limit: Option<usize>,

    /// Fail if any class file cannot be parsed instead of skipping it.
    #[arg(
        long,
        help = "Fail if any class file cannot be parsed instead of skipping it"
    )]
    pub strict: bool,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `grep` command.
///
/// # Errors
///
/// Returns an error if a JAR cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let multi = sources.len() > 1;
    let mut total_matches = 0usize;
    let mut all_matches = Vec::new();
    let mut skipped = 0usize;
    let mut failed = false;

    // `--strict` must see every class file, so it gives up the byte-level
    // pre-filter that makes the default scan fast.
    let scans = map_parallel(&sources, |source| match source {
        Source::Path(path) if args.strict => classfile::scan_grep_complete(path, &args.pattern),
        Source::Path(path) => classfile::scan_grep(path, &args.pattern),
        Source::Archive(data) if args.strict => {
            classfile::scan_grep_complete_reader(&mut Cursor::new(data.as_slice()), &args.pattern)
        }
        Source::Archive(data) => {
            classfile::scan_grep_reader(&mut Cursor::new(data.as_slice()), &args.pattern)
        }
    });

    for (source, scan) in sources.iter().zip(scans) {
        let scan = match scan {
            Ok(scan) => scan,
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
                continue;
            }
        };

        if !scan.skipped.is_empty() {
            ui::skipped_classes(&source.label(), &scan.skipped);
            skipped += scan.skipped.len();
        }
        let matches = scan.items;

        if args.json {
            all_matches.extend(matches);
            continue;
        }

        if matches.is_empty() {
            continue;
        }

        total_matches += matches.len();
        let shown = args
            .limit
            .map_or(matches.len(), |limit| limit.min(matches.len()));

        if multi {
            ui::file_header(&source.label());
        }

        if shown > 0 {
            if args.quiet {
                let mut seen: BTreeSet<&str> = BTreeSet::new();
                for m in &matches[..shown] {
                    seen.insert(m.class_file.as_str());
                }

                for class_file in seen {
                    println!("{class_file}");
                }
            } else {
                ui::render_grep(&matches[..shown]);
            }
        }

        if shown < matches.len() {
            ui::more_matches(matches.len() - shown);
        }
    }

    if args.json {
        println!("{}", to_string_pretty(&all_matches)?);
    } else if total_matches == 0 && !sources.is_empty() && !failed {
        ui::no_results(&format!(
            "No matches found for pattern \"{}\".",
            args.pattern
        ));
    }

    if failed {
        return Err(Error::Failed);
    }

    if args.strict && skipped > 0 {
        return Err(Error::ClassFile(format!(
            "{skipped} class file(s) could not be parsed"
        )));
    }

    Ok(())
}
