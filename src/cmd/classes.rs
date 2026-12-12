//! The `classes` command.

use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{PageArgs, ScanArgs, Source, collect_sources, map_parallel, matches_any};
use crate::core::classfile;
use crate::error::{Error, Result};
use crate::ui;

/// Rows per page before the listing is split.
const PER_PAGE: usize = 20;

/// Arguments for the `classes` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Only list class paths that contain TEXT (repeatable, case-sensitive)
    #[arg(long = "match", value_name = "TEXT")]
    pub matches: Vec<String>,

    /// Output as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output as JSON instead of human-readable text"
    )]
    pub json: bool,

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

/// Run the `classes` command.
///
/// # Errors
///
/// Returns an error if a JAR cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let multi = sources.len() > 1;
    let mut all_entries = Vec::new();
    let mut jars = Vec::new();
    let mut skipped = 0usize;
    let mut failed = false;

    let scans = map_parallel(&sources, |source| match source {
        Source::Path(path) => classfile::scan_classes(path),
        Source::Archive(data) => classfile::scan_classes_reader(&mut Cursor::new(data.as_slice())),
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

        let total = scan.items.len();
        let classes: Vec<_> = scan
            .items
            .into_iter()
            .filter(|entry| matches_any(&args.matches, &entry.name))
            .collect();

        if args.json {
            all_entries.extend(classes);
            continue;
        }

        jars.push(ui::JarClasses {
            label: source.label(),
            classes,
            total,
        });
    }

    if args.json {
        println!("{}", to_string_pretty(&all_entries)?);
    } else {
        let total: usize = jars.iter().map(|jar| jar.classes.len()).sum();

        if total == 0 && !sources.is_empty() && !failed {
            let message = if args.matches.is_empty() {
                "No classes found."
            } else {
                "No classes match the filter."
            };

            ui::no_results(message);
        } else {
            let page = args.page.resolve(total, PER_PAGE);
            ui::render_classes(&jars, multi, &page);
        }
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
    use std::io::{Cursor, Write};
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
        let path = env::temp_dir().join(format!("modcrawl-strict-{}.jar", process::id()));
        fs::write(&path, malformed_jar()).unwrap();

        let args = Args {
            path: vec![path.clone()],
            matches: Vec::new(),
            json: false,
            strict: true,
            page: PageArgs::default(),
            scan: ScanArgs::default(),
        };
        let result = run(&args);

        fs::remove_file(&path).unwrap();

        assert!(matches!(result, Err(Error::ClassFile(_))));
    }
}
