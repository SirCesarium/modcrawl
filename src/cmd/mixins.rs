//! The `mixins` command.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{PageArgs, ScanArgs, Source, collect_sources, map_parallel};
use crate::core::classfile::{
    self, group_mixin_conflicts, group_mixin_overlaps, group_mixin_pairs,
};
use crate::error::{Error, Result};
use crate::ui;

/// Rows per page before a mixin table is split.
const PER_PAGE: usize = 25;

/// Arguments for the `mixins` command.
#[derive(ClapArgs)]
#[allow(clippy::struct_excessive_bools)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Only print mixin class names that contain matches.
    #[arg(
        short = 'q',
        long,
        help = "Only print mixin class names that contain matches"
    )]
    pub quiet: bool,

    /// Output as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output as JSON instead of human-readable text"
    )]
    pub json: bool,

    /// Report targets mixed into by more than one JAR.
    #[arg(
        short = 'o',
        long,
        help = "Report targets mixed into by more than one JAR (requires multiple JARs)"
    )]
    pub overlaps: bool,

    /// Group `--overlaps` output by JAR pair instead of by target.
    #[arg(long, requires = "overlaps")]
    pub pairs: bool,

    /// Report method-level injections into the same target method.
    #[arg(long, conflicts_with = "overlaps")]
    pub conflicts: bool,

    /// Fail if any class file cannot be parsed instead of skipping it.
    #[arg(
        long,
        help = "Fail if any class file cannot be parsed instead of skipping it"
    )]
    pub strict: bool,

    /// Paging options for long text output.
    #[command(flatten)]
    pub page: PageArgs,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `mixins` command.
///
/// # Errors
///
/// Returns an error if a JAR cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;

    if args.conflicts {
        return run_conflicts(args, &sources);
    }

    let multi = sources.len() > 1;
    let mut total_entries = 0usize;
    // (jar_label, MixinEntry) pairs accumulated for overlap detection.
    let mut all_labelled: Vec<(String, classfile::MixinEntry)> = Vec::new();
    let mut all_entries = Vec::new();
    let mut jars = Vec::new();
    let mut skipped = 0usize;
    let mut failed = false;
    let mut printed_jar = false;

    let scans = map_parallel(&sources, |source| scan_mixins_source(args, source));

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
        let entries = scan.items;

        if args.overlaps || args.json {
            for entry in &entries {
                all_labelled.push((source.label(), entry.clone()));
            }
        }

        if args.json || args.overlaps {
            all_entries.extend(entries);
            continue;
        }

        if entries.is_empty() {
            continue;
        }

        total_entries += entries.len();

        if args.quiet {
            if multi {
                if printed_jar {
                    ui::file_separator();
                }

                ui::file_header(&source.label());
                printed_jar = true;
            }

            let mut seen: BTreeSet<&str> = BTreeSet::new();
            for e in &entries {
                seen.insert(e.mixin_class.as_str());
            }

            for class_file in seen {
                println!("{class_file}");
            }
        } else {
            jars.push(ui::JarMixins {
                label: source.label(),
                mixins: entries,
            });
        }
    }

    if args.overlaps {
        render_overlaps(args, &all_labelled)?;
    } else if args.json {
        println!("{}", to_string_pretty(&all_entries)?);
    } else if total_entries == 0 && !sources.is_empty() && !failed {
        ui::no_results("No mixins found.");
    } else {
        let page = args.page.resolve(total_entries, PER_PAGE);
        ui::render_mixins(&jars, multi, &page);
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

/// Render `--overlaps`, optionally grouped by JAR pair.
fn render_overlaps(args: &Args, labelled: &[(String, classfile::MixinEntry)]) -> Result<()> {
    let overlaps = group_mixin_overlaps(labelled);

    if args.pairs {
        let pairs = group_mixin_pairs(&overlaps);

        if args.json {
            println!("{}", to_string_pretty(&pairs)?);
        } else if args.quiet {
            for pair in &pairs {
                println!(
                    "{} <-> {}\t{}",
                    pair.jar_a,
                    pair.jar_b,
                    pair.shared_targets.len()
                );
            }
        } else {
            let page = args.page.resolve(pairs.len(), PER_PAGE);
            ui::render_mixin_pairs(&pairs, &page);
        }
    } else if args.json {
        println!("{}", to_string_pretty(&overlaps)?);
    } else if args.quiet {
        for overlap in &overlaps {
            println!("{}", overlap.target);
        }
    } else {
        let rows: usize = overlaps.iter().map(|overlap| overlap.mixins.len()).sum();
        let page = args.page.resolve(rows, PER_PAGE);
        ui::render_mixin_overlaps(&overlaps, &page);
    }

    Ok(())
}

/// Scan one source for mixin targets.
///
/// `--strict` must see every class file, so it gives up the byte-level
/// pre-filter that makes the default scan fast.
fn scan_mixins_source(
    args: &Args,
    source: &Source,
) -> Result<classfile::ClassScan<classfile::MixinEntry>> {
    match source {
        Source::Path(path) if args.strict => classfile::scan_mixins_complete(path),
        Source::Path(path) => classfile::scan_mixins(path),
        Source::Archive(data) if args.strict => {
            classfile::scan_mixins_complete_reader(&mut Cursor::new(data.as_slice()))
        }
        Source::Archive(data) => classfile::scan_mixins_reader(&mut Cursor::new(data.as_slice())),
    }
}

/// Scan one source for method-level mixin injections.
fn scan_injections_source(
    args: &Args,
    source: &Source,
) -> Result<classfile::ClassScan<classfile::MixinInjection>> {
    match source {
        Source::Path(path) if args.strict => classfile::scan_mixin_injections_complete(path),
        Source::Path(path) => classfile::scan_mixin_injections(path),
        Source::Archive(data) if args.strict => {
            classfile::scan_mixin_injections_complete_reader(&mut Cursor::new(data.as_slice()))
        }
        Source::Archive(data) => {
            classfile::scan_mixin_injections_reader(&mut Cursor::new(data.as_slice()))
        }
    }
}

/// Scan method-level injections and report the methods targeted by more than
/// one JAR.
fn run_conflicts(args: &Args, sources: &[Source]) -> Result<()> {
    let mut entries = Vec::new();
    let mut skipped = 0usize;
    let mut failed = false;

    let scans = map_parallel(sources, |source| scan_injections_source(args, source));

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

        for injection in scan.items {
            entries.push((source.label(), injection));
        }
    }

    let conflicts = group_mixin_conflicts(&entries);

    if args.json {
        println!("{}", to_string_pretty(&conflicts)?);
    } else if args.quiet {
        for conflict in &conflicts {
            println!("{}#{}", conflict.target, conflict.method);
        }
    } else {
        let rows: usize = conflicts
            .iter()
            .map(|conflict| conflict.injections.len())
            .sum();
        let page = args.page.resolve(rows, PER_PAGE);
        ui::render_mixin_conflicts(&conflicts, &page);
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

    fn malformed_jar() -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("com/example/Broken.class", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"not a class file").unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn strict_mode_fails_when_a_class_cannot_be_parsed() {
        let path = env::temp_dir().join(format!("modcrawl-mixins-strict-{}.jar", process::id()));
        fs::write(&path, malformed_jar()).unwrap();

        let args = Args {
            path: vec![path.clone()],
            quiet: false,
            json: false,
            overlaps: false,
            pairs: false,
            conflicts: false,
            strict: true,
            page: PageArgs::default(),
            scan: ScanArgs::default(),
        };
        let result = run(&args);

        fs::remove_file(&path).unwrap();

        assert!(matches!(result, Err(Error::ClassFile(_))));
    }

    #[test]
    fn overlaps_flag_succeeds_with_empty_results() {
        let path = env::temp_dir().join(format!("modcrawl-mixins-empty-{}.jar", process::id()));
        let zip = ZipWriter::new(Cursor::new(Vec::new()));
        let bytes = zip.finish().unwrap().into_inner();
        fs::write(&path, bytes).unwrap();

        let args = Args {
            path: vec![path.clone()],
            quiet: false,
            json: true,
            overlaps: true,
            pairs: false,
            conflicts: false,
            strict: false,
            page: PageArgs::default(),
            scan: ScanArgs::default(),
        };
        assert!(run(&args).is_ok());

        fs::remove_file(&path).unwrap();
    }
}
