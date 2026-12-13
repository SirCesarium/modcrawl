//! Dependency extraction from `paper-plugin.yml`.

use serde_saphyr::from_str;

use super::metadata::{PaperDependencyEntry, PaperPluginMetadata};
use crate::core::dep::types::{DepEntry, DepKind, LoadOrder, VersionRange};
use crate::error::Result;

/// Extracts dependencies from a Paper `paper-plugin.yml` document.
///
/// # Errors
///
/// Returns an error when the YAML is malformed or does not match the schema.
pub fn extract(raw: &str) -> Result<Vec<DepEntry>> {
    let meta = from_str::<PaperPluginMetadata>(raw)?;
    let mut deps = Vec::new();

    let Some(dependencies) = meta.dependencies else {
        return Ok(deps);
    };

    for (name, entry) in dependencies.bootstrap {
        deps.push(paper_dependency(name, &entry.unwrap_or_default()));
    }

    for (name, entry) in dependencies.server {
        deps.push(paper_dependency(name, &entry.unwrap_or_default()));
    }

    Ok(deps)
}

fn paper_dependency(name: String, entry: &PaperDependencyEntry) -> DepEntry {
    let kind = if entry.required.unwrap_or(true) {
        DepKind::Required
    } else {
        DepKind::Optional
    };

    // Paper's `load` describes the dependency relative to this plugin, while
    // `LoadOrder` describes this plugin relative to the dependency.
    let load_order = match entry.load.as_deref() {
        Some(load) if load.eq_ignore_ascii_case("before") => Some(LoadOrder::After),
        Some(load) if load.eq_ignore_ascii_case("after") => Some(LoadOrder::Before),
        _ => None,
    };

    let mut dep = DepEntry::new(name, kind, VersionRange::parse(None));
    if let Some(order) = load_order {
        dep = dep.with_load_order(order);
    }
    dep
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::default_trait_access)]
mod tests {
    use super::*;

    #[test]
    fn extract_paper_dependencies() {
        let yaml = r"
name: TestPlugin
version: '1.0.0'
main: com.example.TestPlugin
dependencies:
  bootstrap:
    BootDep:
      load: BEFORE
      required: true
  server:
    WorldEdit:
      load: BEFORE
      required: true
    PlaceholderAPI:
      required: false
    LatePlugin:
      load: AFTER
";
        let deps = extract(yaml).unwrap();
        assert_eq!(deps.len(), 4);

        assert!(deps.iter().any(|d| d.name == "BootDep"
            && d.kind == DepKind::Required
            && d.load_order == Some(LoadOrder::After)));
        assert!(deps.iter().any(|d| d.name == "WorldEdit"
            && d.kind == DepKind::Required
            && d.load_order == Some(LoadOrder::After)));
        assert!(deps.iter().any(|d| d.name == "PlaceholderAPI"
            && d.kind == DepKind::Optional
            && d.load_order.is_none()));
        assert!(deps.iter().any(|d| d.name == "LatePlugin"
            && d.kind == DepKind::Required
            && d.load_order == Some(LoadOrder::Before)));
    }

    #[test]
    fn extract_optional_after_keeps_both_axes() {
        let yaml = r"
name: TestPlugin
version: '1.0.0'
main: com.example.TestPlugin
dependencies:
  server:
    SoftLate:
      load: AFTER
      required: false
";
        let deps = extract(yaml).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].kind, DepKind::Optional);
        assert_eq!(deps[0].load_order, Some(LoadOrder::Before));
    }

    #[test]
    fn extract_no_dependencies() {
        let yaml = r"
name: TestPlugin
version: '1.0.0'
main: com.example.TestPlugin
";
        let deps = extract(yaml).unwrap();
        assert_eq!(deps, []);
    }
}
