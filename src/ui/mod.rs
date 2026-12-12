//! Terminal presentation layer for the CLI subcommands. `--json` paths bypass
//! it and serialize the core types directly.

pub(crate) mod classes;
pub(crate) mod deps;
pub(crate) mod dupes;
pub(crate) mod filter;
pub(crate) mod grep;
pub(crate) mod labels;
pub(crate) mod lines;
pub(crate) mod loader;
pub(crate) mod metadata;
pub(crate) mod mixins;
pub(crate) mod page;
pub(crate) mod side;
pub(crate) mod style;
pub(crate) mod table;
pub(crate) mod text;

pub(crate) use classes::{JarClasses, render as render_classes};
pub(crate) use deps::render as render_deps;
pub(crate) use dupes::render as render_dupes;
pub(crate) use filter::render as render_filter;
pub(crate) use grep::{JarMatches, more_matches, render as render_grep};
#[cfg(feature = "classfile")]
pub(crate) use lines::skipped_classes;
pub(crate) use lines::{file_error, file_header, file_separator, no_results};
pub(crate) use loader::{
    render as render_loader, render_multi as render_loader_multi,
    render_tagged as render_loader_tagged,
};
pub(crate) use metadata::render as render_metadata;
pub(crate) use mixins::JarMixins;
pub(crate) use mixins::render as render_mixins;
pub(crate) use mixins::render_mixin_conflicts;
pub(crate) use mixins::render_mixin_pairs;
pub(crate) use mixins::render_overlaps as render_mixin_overlaps;
pub(crate) use page::Page;
pub(crate) use side::{render as render_side, render_one as render_side_one};
