//! Dependency kinds, version ranges, and report types.

use std::fmt;

use serde::Serialize;

/// The kind/semantics of a dependency entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum DepKind {
    /// The dependency must be present at runtime.
    Required,
    /// The dependency is optional.
    Optional,
    /// The dependency is recommended to the user.
    Recommended,
    /// The dependency is suggested but not expected.
    Suggested,
    /// The dependency must not be present.
    Incompatible,
    /// The dependency is discouraged but allowed.
    Discouraged,
    /// The entry only declares load order; presence is not required.
    LoadOrder,
}

impl DepKind {
    /// Whether this kind declares that the dependency must be present.
    #[must_use]
    pub fn is_required(self) -> bool {
        self == Self::Required
    }

    /// Whether this kind describes a wanted dependency.
    ///
    /// [`DepKind::Required`], [`DepKind::Optional`], [`DepKind::Recommended`],
    /// and [`DepKind::Suggested`] are positive. [`DepKind::Incompatible`],
    /// [`DepKind::Discouraged`], and [`DepKind::LoadOrder`] are not.
    #[must_use]
    pub fn is_positive(self) -> bool {
        matches!(
            self,
            Self::Required | Self::Optional | Self::Recommended | Self::Suggested
        )
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Required => "*",
            Self::Optional | Self::Recommended | Self::Suggested => "-",
            Self::LoadOrder => "<",
            Self::Incompatible | Self::Discouraged => "!",
        }
    }
}

/// The order in which this mod must load relative to a dependency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum LoadOrder {
    /// This mod must load before the dependency.
    Before,
    /// This mod must load after the dependency.
    After,
}

impl LoadOrder {
    /// Returns the lowercase label used in human-readable output.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

/// A parsed version range with structured bounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct VersionRange {
    /// Lower bound, if the constraint declares one.
    pub min: Option<String>,
    /// Upper bound, if the constraint declares one.
    pub max: Option<String>,
    /// Whether the lower bound is inclusive.
    pub min_inclusive: bool,
    /// Whether the upper bound is inclusive.
    pub max_inclusive: bool,
    /// The constraint exactly as written in the metadata.
    pub raw: Option<String>,
}

impl VersionRange {
    /// Parses a raw version constraint into structured bounds.
    ///
    /// Maven-style ranges (`[1.0,2.0)`), simple comparison constraints
    /// (`<2.0`, `<=2.0`, `>1.0`, `>=1.0<2.0`, `>=1.0`, `>=1.0<=2.0`), exact
    /// constraints (`=1.0`), and tilde/caret/wildcard constraints (`~1.20.1`,
    /// `^1.2`, `1.20.x`) are understood. Plain versions keep exact bounds;
    /// constraint syntax that cannot be parsed keeps [`VersionRange::raw`] and
    /// exposes no structured bounds. Alternatives (`1.0 | 2.0`), unions
    /// (`[1.0,2.0],[3.0,4.0]`), and hyphen ranges (`1.0 - 2.0`) remain raw-only
    /// because one range cannot represent them.
    #[must_use]
    pub fn parse(raw: Option<String>) -> Self {
        let owned = raw.as_ref().filter(|s| !s.is_empty() && *s != "*").cloned();
        match owned {
            None => Self {
                min: None,
                max: None,
                min_inclusive: true,
                max_inclusive: false,
                raw,
            },
            Some(s) if s.starts_with('[') || s.starts_with('(') => Self::parse_maven(&s, raw),
            Some(s) => Self::parse_simple(&s, raw),
        }
    }

    /// Parses a Quilt version specifier into structured bounds.
    ///
    /// Quilt treats a bare version as a caret range (`1.0.0` means
    /// `>=1.0.0 <2.0.0`) and `=1.0.0` as an exact version. Other syntax uses
    /// the same parser as [`VersionRange::parse`].
    #[must_use]
    pub fn parse_quilt(raw: Option<String>) -> Self {
        let Some(trimmed) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::parse(raw);
        };

        if trimmed == "*" || looks_like_constraint(trimmed) {
            return Self::parse(raw);
        }

        if trimmed.contains(" - ") || trimmed.contains('|') {
            return Self::without_bounds(raw);
        }

        let mut parsed = Self::parse(Some(format!("^{trimmed}")));
        parsed.raw = raw;
        parsed
    }

    fn parse_maven(s: &str, raw: Option<String>) -> Self {
        let Some((min_inclusive, inner, max_inclusive)) = maven_parts(s) else {
            return Self::without_bounds(raw);
        };

        if let Some((left, right)) = inner.split_once(',') {
            if right.contains(',') {
                return Self::without_bounds(raw);
            }

            let min = clean_bound(left);
            let max = clean_bound(right);

            let min_malformed = min.is_none() && !left.trim().is_empty();
            let max_malformed = max.is_none() && !right.trim().is_empty();
            if min_malformed || max_malformed || (min.is_none() && max.is_none()) {
                return Self::without_bounds(raw);
            }

            Self {
                min,
                max,
                min_inclusive,
                max_inclusive,
                raw,
            }
        } else {
            let Some(bound) = clean_bound(inner) else {
                return Self::without_bounds(raw);
            };

            Self {
                min: Some(bound.clone()),
                max: Some(bound),
                min_inclusive: true,
                max_inclusive: true,
                raw,
            }
        }
    }

    fn parse_simple(s: &str, raw: Option<String>) -> Self {
        let trimmed = s.trim();

        if trimmed.contains('|') || trimmed.contains(" - ") {
            return Self::without_bounds(raw);
        }

        if trimmed.contains(['[', ']', '(', ')']) {
            return Self::without_bounds(raw);
        }

        if let Some(exact) = trimmed.strip_prefix('=') {
            return match clean_bound(exact) {
                Some(bound) => Self {
                    min: Some(bound.clone()),
                    max: Some(bound),
                    min_inclusive: true,
                    max_inclusive: true,
                    raw,
                },
                None => Self::without_bounds(raw),
            };
        }

        if let Some(max) = trimmed.strip_prefix("<=") {
            return Self::upper_bound(max, true, raw);
        }

        if let Some(max) = trimmed.strip_prefix('<') {
            return Self::upper_bound(max, false, raw);
        }

        if let Some(rest) = trimmed.strip_prefix(">=") {
            if let Some((ge, lt)) = rest.split_once('<') {
                let (lt, max_inclusive) = match lt.strip_prefix('=') {
                    Some(lt) => (lt, true),
                    None => (lt, false),
                };
                let (Some(min), Some(max)) = (clean_bound(ge), clean_bound(lt)) else {
                    return Self::without_bounds(raw);
                };

                return Self {
                    min: Some(min),
                    max: Some(max),
                    min_inclusive: true,
                    max_inclusive,
                    raw,
                };
            }

            return match clean_bound(rest) {
                Some(min) => Self {
                    min: Some(min),
                    max: None,
                    min_inclusive: true,
                    max_inclusive: false,
                    raw,
                },
                None => Self::without_bounds(raw),
            };
        }

        if let Some(min) = trimmed.strip_prefix('>') {
            return match clean_bound(min) {
                Some(min) => Self {
                    min: Some(min),
                    max: None,
                    min_inclusive: false,
                    max_inclusive: false,
                    raw,
                },
                None => Self::without_bounds(raw),
            };
        }

        if let Some((min, max)) = parse_flex(trimmed) {
            return Self {
                min,
                max,
                min_inclusive: true,
                max_inclusive: false,
                raw,
            };
        }

        if looks_like_constraint(trimmed) {
            return Self::without_bounds(raw);
        }

        Self {
            min: Some(trimmed.to_owned()),
            max: Some(trimmed.to_owned()),
            min_inclusive: true,
            max_inclusive: true,
            raw,
        }
    }

    fn upper_bound(bound: &str, inclusive: bool, raw: Option<String>) -> Self {
        match clean_bound(bound) {
            Some(max) => Self {
                min: None,
                max: Some(max),
                min_inclusive: true,
                max_inclusive: inclusive,
                raw,
            },
            None => Self::without_bounds(raw),
        }
    }

    fn without_bounds(raw: Option<String>) -> Self {
        Self {
            min: None,
            max: None,
            min_inclusive: true,
            max_inclusive: false,
            raw,
        }
    }
}

/// Splits a Maven range into its inclusive flags, inner text, and bounds.
///
/// Returns `None` for malformed shapes, including missing delimiters, unions,
/// empty ranges, and the exclusive exact form `(1.0)`.
fn maven_parts(s: &str) -> Option<(bool, &str, bool)> {
    let min_inclusive = s.starts_with('[');
    let max_inclusive = s.ends_with(']');

    if !(s.starts_with('[') || s.starts_with('(')) || !(s.ends_with(']') || s.ends_with(')')) {
        return None;
    }

    let inner = s.get(1..s.len().checked_sub(1)?)?;
    if inner.contains(['[', ']', '(', ')', '|']) {
        return None;
    }

    let has_comma = inner.contains(',');
    let both_inclusive = min_inclusive && max_inclusive;

    if !has_comma && !both_inclusive {
        return None;
    }

    Some((min_inclusive, inner, max_inclusive))
}

/// A bound is usable only when it is a single version token, not another
/// comparison, an alternative, or a value containing whitespace.
fn clean_bound(bound: &str) -> Option<String> {
    let bound = bound.trim();

    if bound.is_empty()
        || bound.chars().any(char::is_whitespace)
        || bound.contains(['<', '>', '|', ',', '=', '[', ']', '(', ')'])
    {
        return None;
    }

    Some(bound.to_owned())
}

/// Splits a version into numeric components and its trailing suffix.
///
/// `None` marks a trailing `x`/`X`/`*` wildcard. The suffix keeps its leading
/// `-` or `+` so callers can preserve it on lower bounds.
fn version_components(version: &str) -> Option<(Vec<Option<u64>>, &str)> {
    let split = version.find(['-', '+']).unwrap_or(version.len());
    let (numeric, suffix) = version.split_at(split);

    let mut parts = Vec::new();
    for piece in numeric.split('.') {
        if matches!(piece, "x" | "X" | "*") {
            parts.push(None);
            continue;
        }
        if piece.is_empty() || !piece.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(Some(piece.parse::<u64>().ok()?));
    }

    let first_wildcard = parts.iter().position(Option::is_none);
    let bad_wildcard = first_wildcard.is_some_and(|i| parts[i..].iter().any(Option::is_some));
    if bad_wildcard {
        return None;
    }

    Some((parts, suffix))
}

/// Renders the concrete components as a dotted version padded to `len`,
/// optionally bumping component `level` first for exclusive upper bounds.
fn rendered(parts: &[Option<u64>], level: Option<usize>, len: usize) -> Option<String> {
    let mut out: Vec<u64> = parts.iter().filter_map(|p| *p).collect();
    if out.is_empty() {
        return None;
    }

    if let Some(level) = level {
        while out.len() <= level {
            out.push(0);
        }
        out[level] = out[level].checked_add(1)?;
        out.truncate(level + 1);
    }

    while out.len() < len {
        out.push(0);
    }

    Some(out.iter().map(u64::to_string).collect::<Vec<_>>().join("."))
}

/// Parses tilde (`~1.20.1`), caret (`^1.2`), and wildcard (`1.20.x`)
/// constraints into `(min, max)` bounds; `None` leaves the decision to the
/// caller because the input may be either an exact version or invalid syntax.
fn parse_flex(trimmed: &str) -> Option<(Option<String>, Option<String>)> {
    if let Some(base) = trimmed
        .strip_prefix('~')
        .or_else(|| trimmed.strip_prefix('^'))
    {
        let is_tilde = trimmed.starts_with('~');
        let (parts, suffix) = version_components(base)?;
        if parts.len() > 3 || parts.iter().any(Option::is_none) {
            return None;
        }

        let len = parts.len();
        let level = if is_tilde {
            len.min(2).saturating_sub(1)
        } else {
            let major = parts[0].unwrap_or(0);
            if major > 0 || len == 1 {
                0
            } else if len == 2 || parts[1] != Some(0) {
                1
            } else {
                2
            }
        };

        let min = format!("{}{suffix}", rendered(&parts, None, 3)?);
        return Some((Some(min), Some(rendered(&parts, Some(level), 3)?)));
    }

    let (parts, suffix) = version_components(trimmed)?;
    if !suffix.is_empty() || parts.len() > 3 || parts.iter().all(Option::is_some) {
        return None;
    }

    let concrete = parts.iter().position(Option::is_none)?;
    let max = if concrete == 0 {
        None // an all-wildcard version ("x") is unbounded
    } else {
        rendered(&parts, Some(concrete - 1), 3)
    };
    Some((rendered(&parts, None, 3), max))
}

/// Returns `true` for inputs that use constraint syntax, even when the concrete
/// shape is unsupported. Exact versions must keep their bounds; malformed
/// constraints must not surface invalid ones.
fn looks_like_constraint(trimmed: &str) -> bool {
    if trimmed.starts_with(['~', '^', '>', '<', '=', '!']) {
        return true;
    }

    trimmed.split('.').any(|part| {
        let head = part.split(['-', '+']).next().unwrap_or(part);
        matches!(head, "x" | "X" | "*")
    })
}

impl fmt::Display for VersionRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(raw) = &self.raw {
            return write!(f, "{raw}");
        }
        write!(f, "*")
    }
}

/// A single dependency entry extracted from mod metadata.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct DepEntry {
    /// Mod or plugin identifier of the dependency.
    pub name: String,
    /// Semantic kind of the dependency.
    pub kind: DepKind,
    /// Declared load order relative to this dependency, if any.
    ///
    /// `Before` means this mod must load before the dependency; `After` means
    /// it must load after it. The field is independent of [`DepEntry::kind`],
    /// so a required dependency can also declare an order.
    pub load_order: Option<LoadOrder>,
    /// Version constraint declared by the metadata.
    pub version_range: VersionRange,
}

impl DepEntry {
    /// Creates a dependency entry from its identifier, kind, and version range.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: DepKind, version_range: VersionRange) -> Self {
        Self {
            name: name.into(),
            kind,
            load_order: None,
            version_range,
        }
    }

    /// Sets the declared load order relative to the dependency.
    #[must_use]
    pub fn with_load_order(mut self, load_order: LoadOrder) -> Self {
        self.load_order = Some(load_order);
        self
    }
}

/// An embedded JAR found inside the main archive.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct JarInJar {
    /// Archive-relative path of the embedded JAR.
    pub path: String,
}

/// Full dependency analysis report for a single JAR.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct DepReport {
    /// Declared dependencies, after merge and deduplication.
    pub dependencies: Vec<DepEntry>,
    /// Embedded JARs discovered inside the scanned archive.
    pub jar_in_jar: Vec<JarInJar>,
}

impl fmt::Display for DepEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let marker = self.kind.marker();
        write!(f, "  {marker} {}", self.name)?;
        if self.version_range.raw.as_deref() == Some("*") {
            write!(f, " *")?;
        } else if self.version_range.raw.is_some()
            || self.version_range.min.is_some()
            || self.version_range.max.is_some()
        {
            write!(f, " ({})", self.version_range)?;
        }
        if let Some(order) = self.load_order {
            write!(f, " [loads {}]", order.label())?;
        }
        Ok(())
    }
}

impl fmt::Display for JarInJar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "  / {}", self.path)
    }
}

impl fmt::Display for DepReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.dependencies.is_empty() && self.jar_in_jar.is_empty() {
            return Ok(());
        }
        let mut has_required = false;
        let mut has_optional = false;
        let mut has_order_only = false;
        for dep in &self.dependencies {
            match dep.kind {
                DepKind::Required => {
                    has_required = true;
                }
                DepKind::Optional | DepKind::Recommended | DepKind::Suggested => {
                    has_optional = true;
                }
                DepKind::LoadOrder => {
                    has_order_only = true;
                }
                _ => {}
            }
        }
        if has_required {
            writeln!(f, "* required")?;
        }
        if has_optional {
            writeln!(f, "- optional/recommended/suggested")?;
        }
        if has_order_only {
            writeln!(f, "< load-order only")?;
        }
        if !self.jar_in_jar.is_empty() {
            writeln!(f, "/ jar-in-jar")?;
        }
        writeln!(f, "------")?;
        writeln!(f)?;

        if !self.dependencies.is_empty() {
            writeln!(f, "Dependencies:")?;
            for dep in &self.dependencies {
                writeln!(f, "{dep}")?;
            }
        }
        if !self.jar_in_jar.is_empty() {
            if !self.dependencies.is_empty() {
                writeln!(f)?;
            }
            writeln!(f, "Jar-in-jar:")?;
            for jij in &self.jar_in_jar {
                writeln!(f, "{jij}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dep_kind_predicates() {
        assert!(DepKind::Required.is_required());
        assert!(DepKind::Required.is_positive());
        assert!(DepKind::Optional.is_positive());
        assert!(DepKind::Recommended.is_positive());
        assert!(DepKind::Suggested.is_positive());
        assert!(!DepKind::Incompatible.is_positive());
        assert!(!DepKind::Discouraged.is_positive());
        assert!(!DepKind::LoadOrder.is_positive());
    }

    #[test]
    fn dep_kind_marker() {
        assert_eq!(DepKind::Required.marker(), "*");
        assert_eq!(DepKind::Optional.marker(), "-");
        assert_eq!(DepKind::Recommended.marker(), "-");
        assert_eq!(DepKind::Suggested.marker(), "-");
        assert_eq!(DepKind::LoadOrder.marker(), "<");
        assert_eq!(DepKind::Incompatible.marker(), "!");
        assert_eq!(DepKind::Discouraged.marker(), "!");
    }

    #[test]
    fn load_order_labels() {
        assert_eq!(LoadOrder::Before.label(), "before");
        assert_eq!(LoadOrder::After.label(), "after");
    }

    #[test]
    fn version_range_none() {
        let v = VersionRange::parse(None);
        assert_eq!(v.min, None);
        assert_eq!(v.max, None);
        assert!(v.min_inclusive);
        assert!(!v.max_inclusive);
        assert_eq!(v.raw, None);
    }

    #[test]
    fn version_range_wildcard() {
        let v = VersionRange::parse(Some("*".to_owned()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, None);
        assert_eq!(v.raw, Some("*".to_owned()));
    }

    #[test]
    fn version_range_empty() {
        let v = VersionRange::parse(Some(String::new()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, None);
    }

    #[test]
    fn version_range_maven_inclusive() {
        let v = VersionRange::parse(Some("[1.0,2.0]".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_maven_exclusive_min() {
        let v = VersionRange::parse(Some("(1.0,2.0]".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(!v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_maven_unbounded_max() {
        let v = VersionRange::parse(Some("[1.0,)".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, None);
        assert!(v.min_inclusive);
        assert!(!v.max_inclusive);
    }

    #[test]
    fn version_range_maven_unbounded_min() {
        let v = VersionRange::parse(Some("(,2.0]".to_owned()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(!v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_maven_exact() {
        let v = VersionRange::parse(Some("[1.0]".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, Some("1.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_malformed_maven_keeps_only_raw() {
        for raw in [
            "[1.0",
            "1.0]",
            "[1.0,2.0,3.0]",
            "(,1.0],[1.2,)",
            "(1.0)",
            "[,]",
            "[ , ]",
            "[1.0,2 .0]",
            "[1.0,2.0] | [3.0,4.0]",
        ] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, None, "min of {raw}");
            assert_eq!(v.max, None, "max of {raw}");
            assert_eq!(v.raw, Some(raw.to_owned()));
        }
    }

    #[test]
    fn version_range_exact_constraint() {
        let v = VersionRange::parse(Some("=1.2.3".to_owned()));
        assert_eq!(v.min, Some("1.2.3".to_owned()));
        assert_eq!(v.max, Some("1.2.3".to_owned()));
        assert!(v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_exclusive_lower_bound() {
        let v = VersionRange::parse(Some(">1.2.3".to_owned()));
        assert_eq!(v.min, Some("1.2.3".to_owned()));
        assert_eq!(v.max, None);
        assert!(!v.min_inclusive);
    }

    #[test]
    fn quilt_bare_version_is_a_caret_range() {
        let v = VersionRange::parse_quilt(Some("1.2.3".to_owned()));
        assert_eq!(v.min, Some("1.2.3".to_owned()));
        assert_eq!(v.max, Some("2.0.0".to_owned()));
        assert_eq!(v.raw, Some("1.2.3".to_owned()));
    }

    #[test]
    fn quilt_explicit_exact_version() {
        let v = VersionRange::parse_quilt(Some("=1.2.3".to_owned()));
        assert_eq!(v.min, Some("1.2.3".to_owned()));
        assert_eq!(v.max, Some("1.2.3".to_owned()));
        assert!(v.max_inclusive);
    }

    #[test]
    fn quilt_constraints_keep_their_bounds() {
        let tilde = VersionRange::parse_quilt(Some("~1.2.3".to_owned()));
        assert_eq!(tilde.min, Some("1.2.3".to_owned()));
        assert_eq!(tilde.max, Some("1.3.0".to_owned()));

        let wildcard = VersionRange::parse_quilt(Some("1.2.x".to_owned()));
        assert_eq!(wildcard.min, Some("1.2.0".to_owned()));
        assert_eq!(wildcard.max, Some("1.3.0".to_owned()));
    }

    #[test]
    fn quilt_hyphen_range_stays_raw() {
        let v = VersionRange::parse_quilt(Some("1.0.0 - 2.0.0".to_owned()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, None);
        assert_eq!(v.raw, Some("1.0.0 - 2.0.0".to_owned()));
    }

    #[test]
    fn version_range_simple_combined() {
        let v = VersionRange::parse(Some(">=1.0<2.0".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(!v.max_inclusive);
    }

    #[test]
    fn version_range_simple_min_only() {
        let v = VersionRange::parse(Some(">=1.0".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, None);
        assert!(v.min_inclusive);
        assert!(!v.max_inclusive);
    }

    #[test]
    fn version_range_simple_max_only() {
        let v = VersionRange::parse(Some("<2.0".to_owned()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(!v.max_inclusive);
    }

    #[test]
    fn version_range_simple_max_inclusive() {
        let v = VersionRange::parse(Some("<=2.0".to_owned()));
        assert_eq!(v.min, None);
        assert_eq!(v.max, Some("2.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_simple_combined_inclusive() {
        for raw in [">=1.0<=2.0", ">=1.0 <=2.0", ">=1.0 <= 2.0"] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, Some("1.0".to_owned()), "min of {raw}");
            assert_eq!(v.max, Some("2.0".to_owned()), "max of {raw}");
            assert!(v.min_inclusive);
            assert!(v.max_inclusive);
            assert_eq!(v.raw, Some(raw.to_owned()));
        }
    }

    #[test]
    fn version_range_simple_exact() {
        let v = VersionRange::parse(Some("1.0".to_owned()));
        assert_eq!(v.min, Some("1.0".to_owned()));
        assert_eq!(v.max, Some("1.0".to_owned()));
        assert!(v.min_inclusive);
        assert!(v.max_inclusive);
    }

    #[test]
    fn version_range_flex_bounds() {
        for (raw, min, max) in [
            ("~1.20.1", "1.20.1", "1.21.0"),
            ("~1.20", "1.20.0", "1.21.0"),
            ("~1", "1.0.0", "2.0.0"),
            ("^1.2", "1.2.0", "2.0.0"),
            ("^1.2.3", "1.2.3", "2.0.0"),
            ("^0.2.3", "0.2.3", "0.3.0"),
            ("^0.0.3", "0.0.3", "0.0.4"),
            ("~1.20.1-beta", "1.20.1-beta", "1.21.0"),
            ("~1.20.1+build", "1.20.1+build", "1.21.0"),
            ("^1.20.1-beta", "1.20.1-beta", "2.0.0"),
        ] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, Some(min.to_owned()), "min of {raw}");
            assert_eq!(v.max, Some(max.to_owned()), "max of {raw}");
            assert!(v.min_inclusive);
            assert!(!v.max_inclusive);
            assert_eq!(v.raw, Some(raw.to_owned()));
        }
    }

    #[test]
    fn version_range_wildcard_bounds() {
        for (raw, min, max) in [
            ("1.20.x", Some("1.20.0"), Some("1.21.0")),
            ("1.x", Some("1.0.0"), Some("2.0.0")),
        ] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, min.map(String::from), "min of {raw}");
            assert_eq!(v.max, max.map(String::from), "max of {raw}");
            assert!(v.min_inclusive);
            assert!(!v.max_inclusive);
        }
        let bare = VersionRange::parse(Some("x".to_owned()));
        assert_eq!(bare.min, None);
        assert_eq!(bare.max, None);
        assert_eq!(bare.raw, Some("x".to_owned()));
    }

    #[test]
    fn version_range_unsupported_constraints_have_no_bounds() {
        for raw in [
            "~abc",
            "1.x.3",
            "1.20.x.3",
            "1.20.x-beta",
            "~1.2.3.4",
            "^0.0.3.4",
            ">=1.20 | <1.21",
            "1.0.0 - 2.0.0",
            ">=1.0 >=2.0",
            ">=1.0<=2.0<3.0",
            ">=1.0,<=2.0",
        ] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, None, "min of {raw}");
            assert_eq!(v.max, None, "max of {raw}");
            assert!(!v.max_inclusive);
            assert_eq!(v.raw, Some(raw.to_owned()));
        }
    }

    #[test]
    fn version_range_exact_versions_stay_exact() {
        for raw in ["1.20.1", "1.20.1-beta", "1.20.1+build", "1.20.1-rc.1+build"] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, Some(raw.to_owned()), "min of {raw}");
            assert_eq!(v.max, Some(raw.to_owned()), "max of {raw}");
            assert!(v.max_inclusive);
        }
    }

    #[test]
    fn version_range_overflow_has_no_bounds() {
        for raw in ["^18446744073709551615.0.0", "~18446744073709551615"] {
            let v = VersionRange::parse(Some(raw.to_owned()));
            assert_eq!(v.min, None, "min of {raw}");
            assert_eq!(v.max, None, "max of {raw}");
            assert_eq!(v.raw, Some(raw.to_owned()));
        }
    }

    #[test]
    fn version_range_display_falls_back_to_raw() {
        let v = VersionRange::parse(Some("[1.0,2.0]".to_owned()));
        assert_eq!(v.to_string(), "[1.0,2.0]");
    }

    #[test]
    fn version_range_display_wildcard_when_no_raw() {
        let v = VersionRange {
            min: Some("1.0".to_owned()),
            max: Some("2.0".to_owned()),
            min_inclusive: true,
            max_inclusive: true,
            raw: None,
        };
        assert_eq!(v.to_string(), "*");
    }

    #[test]
    fn dep_entry_new() {
        let vr = VersionRange::parse(Some(">=1.0".to_owned()));
        let e = DepEntry::new("test-mod", DepKind::Required, vr);
        assert_eq!(e.name, "test-mod");
        assert_eq!(e.kind, DepKind::Required);
        assert_eq!(e.version_range.min, Some("1.0".to_owned()));
    }

    #[test]
    fn dep_entry_display_with_version() {
        let e = DepEntry::new(
            "foo",
            DepKind::Required,
            VersionRange::parse(Some("1.0".to_owned())),
        );
        let s = e.to_string();
        assert!(s.contains('*'));
        assert!(s.contains("foo"));
        assert!(s.contains("1.0"));
    }

    #[test]
    fn dep_entry_display_without_version() {
        let e = DepEntry::new("bar", DepKind::Optional, VersionRange::parse(None));
        let s = e.to_string();
        assert!(s.contains('-'));
        assert!(s.contains("bar"));
        assert!(!s.contains('('));
    }

    #[test]
    fn dep_entry_display_with_wildcard() {
        let e = DepEntry::new(
            "foo",
            DepKind::Required,
            VersionRange::parse(Some("*".to_owned())),
        );
        let s = e.to_string();
        assert!(s.contains('*'));
        assert!(s.contains("foo"));
        assert!(!s.contains('('));
        assert!(!s.contains(')'));
        assert_eq!(s, "  * foo *");
    }

    #[test]
    fn jar_in_jar_display() {
        let j = JarInJar {
            path: "libs/foo.jar".to_owned(),
        };
        assert_eq!(j.to_string(), "  / libs/foo.jar");
    }

    #[test]
    fn dep_report_empty() {
        let r = DepReport {
            dependencies: vec![],
            jar_in_jar: vec![],
        };
        assert_eq!(r.to_string(), "");
    }

    #[test]
    fn dep_report_only_required() {
        let r = DepReport {
            dependencies: vec![DepEntry::new(
                "a",
                DepKind::Required,
                VersionRange::parse(None),
            )],
            jar_in_jar: vec![],
        };
        let s = r.to_string();
        assert!(s.contains("* required"));
        assert!(!s.contains("optional"));
        assert!(!s.contains("load-order only"));
        assert!(!s.contains("jar-in-jar"));
        assert!(s.contains("Dependencies:"));
    }

    #[test]
    fn dep_report_with_optional() {
        let r = DepReport {
            dependencies: vec![
                DepEntry::new("a", DepKind::Required, VersionRange::parse(None)),
                DepEntry::new("b", DepKind::Optional, VersionRange::parse(None)),
            ],
            jar_in_jar: vec![],
        };
        let s = r.to_string();
        assert!(s.contains("* required"));
        assert!(s.contains("- optional/recommended/suggested"));
        assert!(!s.contains("load-order only"));
    }

    #[test]
    fn dep_report_without_required_omits_required_legend() {
        let r = DepReport {
            dependencies: vec![
                DepEntry::new("a", DepKind::Optional, VersionRange::parse(None)),
                DepEntry::new("b", DepKind::LoadOrder, VersionRange::parse(None)),
            ],
            jar_in_jar: vec![],
        };
        let s = r.to_string();
        assert!(!s.contains("* required"));
        assert!(s.contains("- optional/recommended/suggested"));
        assert!(s.contains("< load-order only"));
    }

    #[test]
    fn dep_report_with_load_order_only_entry() {
        let r = DepReport {
            dependencies: vec![
                DepEntry::new("a", DepKind::Required, VersionRange::parse(None)),
                DepEntry::new("b", DepKind::LoadOrder, VersionRange::parse(None)),
            ],
            jar_in_jar: vec![],
        };
        let s = r.to_string();
        assert!(s.contains("< load-order only"));
    }

    #[test]
    fn dep_entry_display_with_load_order() {
        let e = DepEntry::new(
            "foo",
            DepKind::Required,
            VersionRange::parse(Some(">=1.0".to_owned())),
        )
        .with_load_order(LoadOrder::Before);

        assert!(e.to_string().contains("[loads before]"));
    }

    #[test]
    fn dep_report_with_jar_in_jar() {
        let r = DepReport {
            dependencies: vec![DepEntry::new(
                "a",
                DepKind::Required,
                VersionRange::parse(None),
            )],
            jar_in_jar: vec![JarInJar {
                path: "libs/foo.jar".to_owned(),
            }],
        };
        let s = r.to_string();
        assert!(s.contains("/ jar-in-jar"));
        assert!(s.contains("Jar-in-jar:"));
    }

    #[test]
    fn dep_report_legend_only_required() {
        let r = DepReport {
            dependencies: vec![DepEntry::new(
                "x",
                DepKind::Required,
                VersionRange::parse(None),
            )],
            jar_in_jar: vec![],
        };
        let s = r.to_string();
        assert!(!s.contains("- optional"));
        assert!(!s.contains("< load"));
        assert!(!s.contains("/ jar-in-jar"));
    }
}
