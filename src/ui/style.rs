//! Terminal palette: base text inherits the theme and accents use ANSI colors,
//! so light and dark themes stay readable without truecolor.

use anstyle::{AnsiColor, Color, Style};

use super::text;
use crate::core::dep::types::DepKind;
use crate::core::detect_mod_type::{ModType, PluginType};
use crate::core::side::Side;

/// Secondary text: counts, values, and quiet labels.
pub(crate) const MUTED: Color = Color::Ansi(AnsiColor::BrightBlack);
/// Accent for section titles and links.
pub(crate) const PURPLE: Color = Color::Ansi(AnsiColor::BrightMagenta);
/// Softer purple for link text.
pub(crate) const PURPLE_SOFT: Color = Color::Ansi(AnsiColor::Magenta);
/// `NeoForge` accent.
pub(crate) const ORANGE: Color = Color::Ansi(AnsiColor::BrightYellow);
/// Optional dependencies and warnings.
pub(crate) const AMBER: Color = Color::Ansi(AnsiColor::Yellow);
/// Incompatible dependencies and conflicts.
pub(crate) const RED: Color = Color::Ansi(AnsiColor::Red);
/// Quilt, Bungee, and Velocity accents.
pub(crate) const ROSE: Color = Color::Ansi(AnsiColor::Magenta);
/// Server side and successful states.
pub(crate) const GREEN: Color = Color::Ansi(AnsiColor::Green);
/// Client side and load-before dependencies.
pub(crate) const CYAN: Color = Color::Ansi(AnsiColor::Cyan);

/// Foreground color for a loader or plugin type.
pub(crate) fn loader_color(t: &ModType) -> Color {
    match t {
        ModType::Fabric => PURPLE,
        ModType::Quilt | ModType::Plugin(PluginType::Bungee | PluginType::Velocity) => ROSE,
        ModType::Forge(_) => AMBER,
        ModType::NeoForge => ORANGE,
        ModType::Plugin(PluginType::Bukkit | PluginType::Paper) => GREEN,
        ModType::Unknown => MUTED,
    }
}

/// Loader name in the loader's color.
pub(crate) fn loader_style(t: &ModType) -> Style {
    Style::new().fg_color(Some(loader_color(t)))
}

/// Foreground color for a side classification.
pub(crate) fn side_color(side: Side) -> Color {
    match side {
        Side::Client => CYAN,
        Side::Server => GREEN,
        Side::Both | Side::Unknown => MUTED,
    }
}

/// Side label in the side's color.
pub(crate) fn side_style(side: Side) -> Style {
    Style::new().fg_color(Some(side_color(side)))
}

/// Lowercase side label.
pub(crate) fn side_label(side: Side) -> &'static str {
    match side {
        Side::Client => "client",
        Side::Server => "server",
        Side::Both => "both",
        Side::Unknown => "unknown",
    }
}

/// Foreground color for a dependency kind.
pub(crate) fn kind_color(kind: DepKind) -> Color {
    match kind {
        DepKind::Required => MUTED,
        DepKind::Optional | DepKind::Recommended | DepKind::Suggested => AMBER,
        DepKind::LoadBefore => CYAN,
        DepKind::Incompatible | DepKind::Discouraged => RED,
    }
}

/// Style for a dependency kind label in the deps table.
pub(crate) fn kind_style(kind: DepKind) -> Style {
    Style::new().fg_color(Some(kind_color(kind)))
}

/// Human label for a dependency kind.
pub(crate) fn kind_label(kind: DepKind) -> &'static str {
    match kind {
        DepKind::Required => "required",
        DepKind::Optional => "optional",
        DepKind::Recommended => "recommended",
        DepKind::Suggested => "suggested",
        DepKind::LoadBefore => "load-before",
        DepKind::Incompatible => "incompatible",
        DepKind::Discouraged => "discouraged",
    }
}

/// Primary text style. Leaving the foreground unset makes the terminal theme
/// choose a readable color for both light and dark backgrounds.
pub(crate) fn fg() -> Style {
    Style::new()
}

/// Secondary text style.
pub(crate) fn muted() -> Style {
    Style::new().fg_color(Some(MUTED))
}

/// Tertiary text style used for table headers, field labels, and rules.
pub(crate) fn dim() -> Style {
    Style::new().dimmed()
}

/// Bold text in `color`, used for section titles and state labels.
pub(crate) fn bold(color: Color) -> Style {
    Style::new().bold().fg_color(Some(color))
}

/// Link text: soft accent with an underline.
pub(crate) fn link() -> Style {
    Style::new().fg_color(Some(PURPLE_SOFT)).underline()
}

/// Wrap `text` in `style`, replacing terminal control characters first. A plain
/// style emits nothing, so `anstream` stripping on piped output needs no branch
/// here.
pub(crate) fn paint(style: Style, text: &str) -> String {
    let text = text::sanitize(text);

    if style.is_plain() {
        text.into_owned()
    } else {
        format!("{style}{text}{style:#}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painted_data_cannot_emit_terminal_sequences() {
        let painted = paint(Style::new().bold(), "before\u{1b}[2Jafter");

        assert!(!painted.contains("\u{1b}[2J"));
        assert!(painted.contains("before\u{FFFD}[2Jafter"));
    }
}
