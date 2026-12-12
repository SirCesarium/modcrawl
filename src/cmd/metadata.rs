//! The `metadata` command.

use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{PageArgs, ScanArgs, Source, collect_sources, map_parallel};
use crate::core::metadata::{read_metadata, read_metadata_reader};
use crate::error::{Error, Result};
use crate::ui;

/// JAR reports per page before the listing is split.
const PER_PAGE: usize = 4;

/// Arguments for the `metadata` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Output as JSON instead of human-readable text
    #[arg(short, long)]
    pub json: bool,

    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Paging options for long text output.
    #[command(flatten)]
    pub page: PageArgs,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `metadata` command.
///
/// # Errors
///
/// Returns an error if an archive cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let multi = sources.len() > 1;
    let mut entries = Vec::new();
    let mut reports = Vec::new();
    let mut failed = false;

    let metas = map_parallel(&sources, |source| match source {
        Source::Path(path) => read_metadata(path),
        Source::Archive(data) => read_metadata_reader(&mut Cursor::new(data.as_slice())),
    });

    for (source, meta) in sources.iter().zip(metas) {
        let meta = match meta {
            Ok(m) => m,
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
                continue;
            }
        };

        if args.json {
            entries.push(meta);
            continue;
        }

        reports.push((source.label(), meta));
    }

    if args.json {
        if multi {
            println!("{}", to_string_pretty(&entries)?);
        } else if let Some(meta) = entries.first() {
            println!("{}", to_string_pretty(meta)?);
        }
    } else {
        let page = args.page.resolve(reports.len(), PER_PAGE);

        for (index, (label, meta)) in reports[page.start()..page.end()].iter().enumerate() {
            if multi {
                if index > 0 {
                    ui::file_separator();
                }

                ui::file_header(label);
            }

            ui::render_metadata(meta);
        }

        page.footer("JAR", "JARs");
    }

    if failed {
        return Err(Error::Failed);
    }

    Ok(())
}
