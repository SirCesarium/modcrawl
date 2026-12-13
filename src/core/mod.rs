//! Core analysis primitives: loader detection, metadata, dependencies, and
//! optional class-file inspection.
//!
//! The public paths under `modcrawl::core` are supported API, not an
//! implementation detail. They follow the same compatibility policy as the
//! root re-exports: paths and signatures stay stable within a major release,
//! and `#[non_exhaustive]` types can gain fields or variants.
//!
//! Most callers can use the crate-root re-exports. Reach into this module for
//! [`loaders::register_all`], which fills a [`Registry`] with the built-in
//! handlers, or for loader-specific payload types under [`metadata`].

use std::sync::LazyLock;

use crate::core::registry::Registry;

/// Global registry containing every built-in mod and plugin handler.
pub static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let mut r = Registry::new();
    loaders::register_all(&mut r);
    r
});

pub mod dep;
pub mod detect_mod_type;
mod embedded;
pub mod graph;
pub mod identify;
pub mod loaders;
pub mod metadata;
pub mod registry;
pub mod side;

#[cfg(feature = "classfile")]
pub mod classfile;
