//! Class-file inspection: class listings, constant-pool search, mixin targets,
//! and duplicate-class detection.
//!
//! The jars embedded in an archive are part of it: their classes are included
//! too, and every report points at them as `<jar>!/<entry>`.
//!
//! # API shape
//!
//! Each scan comes in up to four public forms. `foo` reads a path, `foo_reader`
//! reads any [`Read`](std::io::Read), and their `scan_` counterparts return a
//! [`ClassScan`] with the entries that could not be parsed. The crate-internal
//! `*_complete` variants parse every candidate instead of trusting the
//! byte-level pre-filter, which is what `--strict` needs.

mod dupes;
#[cfg(test)]
mod fixtures;
mod grep;
mod list;
mod mixin_extract;
mod mixins;
mod parse;
mod pool;
mod scan;
mod side;

#[cfg(feature = "cli")]
pub(crate) use dupes::ClassIndex;
pub use dupes::{
    ConflictEntry, DupEntry, find_duplicates, find_duplicates_buffers, group_conflicts,
};
pub use grep::{GrepMatch, grep, grep_reader, scan_grep, scan_grep_reader};
#[cfg(any(feature = "cli", test))]
pub(crate) use grep::{scan_grep_complete, scan_grep_complete_reader};
pub use list::{ClassEntry, list_classes, list_classes_reader, scan_classes, scan_classes_reader};
pub use mixins::{
    ConflictInjection, MixinConflict, MixinEntry, MixinInjection, MixinOverlap, MixinPairOverlap,
    OverlapEntry, find_mixin_conflicts, find_mixin_conflicts_buffers, find_mixin_overlaps,
    find_mixin_overlaps_buffers, group_mixin_conflicts, group_mixin_overlaps, group_mixin_pairs,
    mixins, mixins_reader, scan_mixin_injections, scan_mixin_injections_reader, scan_mixins,
    scan_mixins_reader,
};
#[cfg(any(feature = "cli", test))]
pub(crate) use mixins::{
    scan_mixin_injections_complete, scan_mixin_injections_complete_reader, scan_mixins_complete,
    scan_mixins_complete_reader,
};
pub use scan::{ClassScan, SkippedClass};
pub(crate) use side::{references_server_classes, scan_mod_side, scan_root_mod_side};
