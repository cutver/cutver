use std::fmt::Display;
use std::io::IsTerminal;

/// Official Larimar mineral palette tokens from the Cutver design system.
///
/// Mirrors Layer 1/2/3 dark volcanic terminal tokens defined in `cutver.dev/src/styles/tokens.css`.
pub mod larimar {
    /// Larimar highlight (`#75ddea`).
    pub const ACCENT_300: (u8, u8, u8) = (117, 221, 234);
    /// Larimar primary brand/accent (`#38c6d6`).
    pub const ACCENT_400: (u8, u8, u8) = (56, 198, 214);
    /// Larimar deep accent (`#1ca3b5`).
    pub const ACCENT_500: (u8, u8, u8) = (28, 163, 181);
    /// Larimar ink used on solid Larimar badges (`#041e22`).
    pub const ACCENT_950: (u8, u8, u8) = (4, 30, 34);
    /// Volcanic Basalt muted text (`#7e8f96`).
    pub const BASALT_MUTED: (u8, u8, u8) = (126, 143, 150);
    /// Volcanic Basalt border and tree connectors (`#324046`).
    pub const BASALT_BORDER: (u8, u8, u8) = (50, 64, 70);
    /// Mineral Jade success/verified status (`#5cc489`).
    pub const VERIFIED: (u8, u8, u8) = (92, 196, 137);
    /// Amber warning status (`#f0b429`).
    pub const WARN: (u8, u8, u8) = (240, 180, 41);
    /// Coral danger/error status (`#f87171`).
    pub const DANGER: (u8, u8, u8) = (248, 113, 113);

    pub const SGR_ACCENT_BRIGHT: &str = "\x1b[38;2;117;221;234m";
    pub const SGR_ACCENT: &str = "\x1b[38;2;56;198;214m";
    pub const SGR_MUTED: &str = "\x1b[38;2;126;143;150m";
    pub const SGR_BORDER: &str = "\x1b[38;2;50;64;70m";
    pub const SGR_SUCCESS: &str = "\x1b[38;2;92;196;137m";
    pub const SGR_WARNING: &str = "\x1b[38;2;240;180;41m";
    pub const SGR_ERROR: &str = "\x1b[38;2;248;113;113m";
    pub const SGR_BADGE: &str = "\x1b[1;38;2;4;30;34;48;2;56;198;214m";
}

/// Color fidelity level selected for a terminal stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLevel {
    None,
    Ansi16,
    TrueColor,
}

/// Stream target to evaluate color support for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

impl Stream {
    fn is_terminal(self) -> bool {
        match self {
            Stream::Stdout => std::io::stdout().is_terminal(),
            Stream::Stderr => std::io::stderr().is_terminal(),
        }
    }
}

/// Detects whether colors should be enabled based on standard environment variables
/// and terminal detection.
///
/// Precedence:
/// 1. `CLICOLOR_FORCE`: if present and != "0", colors enabled.
/// 2. `NO_COLOR`: if present and non-empty, colors disabled (per no-color.org).
/// 3. `CLICOLOR`: if present and == "0", colors disabled.
/// 4. Terminal detection: enabled if the target stream is a TTY.
pub fn colors_enabled_for_stream(stream: Stream) -> bool {
    colors_enabled_with_env(
        stream.is_terminal(),
        std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
        std::env::var_os("CLICOLOR_FORCE").map(|v| v != "0"),
        std::env::var_os("CLICOLOR").map(|v| v != "0"),
    )
}

/// Pure helper to determine color enablement from explicit flags.
pub fn colors_enabled_with_env(
    is_tty: bool,
    no_color: bool,
    clicolor_force: Option<bool>,
    clicolor: Option<bool>,
) -> bool {
    if clicolor_force == Some(true) {
        return true;
    }

    if no_color {
        return false;
    }

    if clicolor == Some(false) {
        return false;
    }

    is_tty
}

/// Pure helper determining whether the terminal environment advertises 24-bit truecolor support.
pub fn truecolor_enabled_with_env(colorterm: Option<&str>, term_program: Option<&str>, wt_session: bool) -> bool {
    if let Some(ct) = colorterm {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("truecolor") || lower.contains("24bit") {
            return true;
        }
    }
    if wt_session {
        return true;
    }
    matches!(
        term_program,
        Some("WezTerm" | "iTerm.app" | "vscode" | "Alacritty" | "ghostty" | "kitty" | "Hyper")
    )
}

/// Resolves the [`ColorLevel`] for the given output stream.
pub fn color_level_for_stream(stream: Stream) -> ColorLevel {
    if !colors_enabled_for_stream(stream) {
        return ColorLevel::None;
    }
    let colorterm = std::env::var("COLORTERM").ok();
    let term_program = std::env::var("TERM_PROGRAM").ok();
    let wt_session = std::env::var_os("WT_SESSION").is_some_and(|v| !v.is_empty());
    if truecolor_enabled_with_env(colorterm.as_deref(), term_program.as_deref(), wt_session) {
        ColorLevel::TrueColor
    } else {
        ColorLevel::Ansi16
    }
}

/// Terminal style configuration bound to the Larimar mineral palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    level: ColorLevel,
}

impl Theme {
    /// Create a theme explicitly enabled (Larimar truecolor) or disabled.
    pub const fn new(enabled: bool) -> Self {
        let level = if enabled {
            ColorLevel::TrueColor
        } else {
            ColorLevel::None
        };
        Self { level }
    }

    /// Create a theme with an explicit color fidelity level.
    pub const fn with_level(level: ColorLevel) -> Self {
        Self { level }
    }

    /// Auto-detect theme settings for stdout.
    pub fn stdout() -> Self {
        Self::with_level(color_level_for_stream(Stream::Stdout))
    }

    /// Auto-detect theme settings for stderr.
    pub fn stderr() -> Self {
        Self::with_level(color_level_for_stream(Stream::Stderr))
    }

    /// Returns whether colors are enabled for this theme.
    pub const fn is_enabled(self) -> bool {
        !matches!(self.level, ColorLevel::None)
    }

    /// Returns the active color fidelity level.
    pub const fn level(self) -> ColorLevel {
        self.level
    }

    /// Accent style: Larimar `#38c6d6` (target versions, tags, fix commands).
    pub fn accent<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_ACCENT, "\x1b[36m")
    }

    /// Bright accent style: Larimar 300 `#75ddea` (highlights, headers).
    pub fn accent_bright<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_ACCENT_BRIGHT, "\x1b[96m")
    }

    /// Muted style: Volcanic Basalt `#7e8f96` (secondary labels, paths).
    pub fn muted<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_MUTED, "\x1b[90m")
    }

    /// Border style: Volcanic Basalt `#324046` (box-drawing borders and connectors).
    pub fn border<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_BORDER, "\x1b[90m")
    }

    /// Success style: Mineral Jade `#5cc489`.
    pub fn success<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_SUCCESS, "\x1b[32m")
    }

    /// Warning style: Amber `#f0b429`.
    pub fn warning<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_WARNING, "\x1b[33m")
    }

    /// Error style: Coral `#f87171`.
    pub fn error<T: Display>(&self, text: T) -> String {
        self.wrap_semantic(text, larimar::SGR_ERROR, "\x1b[31m")
    }

    /// Bold style.
    pub fn bold<T: Display>(&self, text: T) -> String {
        match self.level {
            ColorLevel::None => text.to_string(),
            ColorLevel::Ansi16 | ColorLevel::TrueColor => format!("\x1b[1m{text}\x1b[0m"),
        }
    }

    /// Solid Larimar mineral pill badge for headers and status callouts.
    pub fn badge<T: Display>(&self, text: T) -> String {
        match self.level {
            ColorLevel::TrueColor => format!("{} {text} \x1b[0m", larimar::SGR_BADGE),
            ColorLevel::Ansi16 => format!("\x1b[1;36m[{text}]\x1b[0m"),
            ColorLevel::None => text.to_string(),
        }
    }

    /// Success icon: ✔
    pub fn success_icon(&self) -> String {
        self.success("✔")
    }

    /// Error icon: ✖
    pub fn error_icon(&self) -> String {
        self.error("✖")
    }

    /// Info icon: ℹ
    pub fn info_icon(&self) -> String {
        self.warning("ℹ")
    }

    /// Bullet icon: •
    pub fn bullet(&self) -> String {
        if self.is_enabled() {
            self.muted("•")
        } else {
            "•".to_string()
        }
    }

    /// Arrow icon: ->
    pub fn arrow(&self) -> String {
        if self.is_enabled() {
            self.muted("->")
        } else {
            "->".to_string()
        }
    }

    fn wrap_semantic<T: Display>(&self, text: T, truecolor: &str, ansi16: &str) -> String {
        match self.level {
            ColorLevel::TrueColor => format!("{truecolor}{text}\x1b[0m"),
            ColorLevel::Ansi16 => format!("{ansi16}{text}\x1b[0m"),
            ColorLevel::None => text.to_string(),
        }
    }
}

pub fn success_icon() -> String {
    Theme::stdout().success_icon()
}

pub fn error_icon() -> String {
    Theme::stderr().error_icon()
}

pub fn info_icon() -> String {
    Theme::stdout().info_icon()
}

pub fn bullet() -> String {
    Theme::stdout().bullet()
}

pub fn arrow() -> String {
    Theme::stdout().arrow()
}

pub fn accent<T: Display>(text: T) -> String {
    Theme::stdout().accent(text)
}

pub fn muted<T: Display>(text: T) -> String {
    Theme::stdout().muted(text)
}

pub fn success<T: Display>(text: T) -> String {
    Theme::stdout().success(text)
}

pub fn warning<T: Display>(text: T) -> String {
    Theme::stdout().warning(text)
}

/// Emits a non-fatal degradation warning to stderr with its causal rationale (Pillar III.4).
///
/// This is the single warning-rendering helper for the boundary layer (Pillar V.6). Callers that
/// have a separate cause format `"{context}: {cause}"` into `message` before calling.
pub fn warn_degradation(message: impl Display) {
    eprintln!("{}", Theme::stderr().warning(format!("warning: {message}")));
}

pub fn error<T: Display>(text: T) -> String {
    Theme::stderr().error(text)
}

pub fn bold<T: Display>(text: T) -> String {
    Theme::stdout().bold(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_colors_enabled_logic() {
        assert!(colors_enabled_with_env(true, false, None, None));
        assert!(!colors_enabled_with_env(false, false, None, None));
        assert!(!colors_enabled_with_env(true, true, None, None));
        assert!(colors_enabled_with_env(true, true, Some(true), None));
        assert!(colors_enabled_with_env(false, true, Some(true), None));
        assert!(!colors_enabled_with_env(true, true, Some(false), None));
        assert!(!colors_enabled_with_env(true, false, None, Some(false)));
        assert!(!colors_enabled_with_env(false, false, None, Some(true)));
    }

    #[test]
    fn test_truecolor_detection() {
        assert!(truecolor_enabled_with_env(Some("truecolor"), None, false));
        assert!(truecolor_enabled_with_env(Some("24bit"), None, false));
        assert!(truecolor_enabled_with_env(Some("TRUECOLOR"), None, false));
        assert!(truecolor_enabled_with_env(None, None, true));
        assert!(truecolor_enabled_with_env(None, Some("vscode"), false));
        assert!(truecolor_enabled_with_env(None, Some("WezTerm"), false));
        assert!(!truecolor_enabled_with_env(None, None, false));
        assert!(!truecolor_enabled_with_env(Some("256color"), Some("Apple_Terminal"), false));
    }

    #[test]
    fn test_theme_larimar_truecolor_output() {
        let theme = Theme::new(true);
        assert_eq!(theme.level(), ColorLevel::TrueColor);
        assert_eq!(theme.accent("test"), "\x1b[38;2;56;198;214mtest\x1b[0m");
        assert_eq!(theme.accent_bright("test"), "\x1b[38;2;117;221;234mtest\x1b[0m");
        assert_eq!(theme.muted("test"), "\x1b[38;2;126;143;150mtest\x1b[0m");
        assert_eq!(theme.border("─"), "\x1b[38;2;50;64;70m─\x1b[0m");
        assert_eq!(theme.success("test"), "\x1b[38;2;92;196;137mtest\x1b[0m");
        assert_eq!(theme.warning("test"), "\x1b[38;2;240;180;41mtest\x1b[0m");
        assert_eq!(theme.error("test"), "\x1b[38;2;248;113;113mtest\x1b[0m");
        assert_eq!(theme.bold("test"), "\x1b[1mtest\x1b[0m");
        assert_eq!(theme.badge("LAB"), "\x1b[1;38;2;4;30;34;48;2;56;198;214m LAB \x1b[0m");
        assert_eq!(theme.success_icon(), "\x1b[38;2;92;196;137m✔\x1b[0m");
        assert_eq!(theme.error_icon(), "\x1b[38;2;248;113;113m✖\x1b[0m");
        assert_eq!(theme.info_icon(), "\x1b[38;2;240;180;41mℹ\x1b[0m");
        assert_eq!(theme.bullet(), "\x1b[38;2;126;143;150m•\x1b[0m");
        assert_eq!(theme.arrow(), "\x1b[38;2;126;143;150m->\x1b[0m");
    }

    #[test]
    fn test_theme_ansi16_fallback_output() {
        let theme = Theme::with_level(ColorLevel::Ansi16);
        assert_eq!(theme.level(), ColorLevel::Ansi16);
        assert_eq!(theme.accent("test"), "\x1b[36mtest\x1b[0m");
        assert_eq!(theme.accent_bright("test"), "\x1b[96mtest\x1b[0m");
        assert_eq!(theme.muted("test"), "\x1b[90mtest\x1b[0m");
        assert_eq!(theme.border("─"), "\x1b[90m─\x1b[0m");
        assert_eq!(theme.success("test"), "\x1b[32mtest\x1b[0m");
        assert_eq!(theme.warning("test"), "\x1b[33mtest\x1b[0m");
        assert_eq!(theme.error("test"), "\x1b[31mtest\x1b[0m");
        assert_eq!(theme.badge("LAB"), "\x1b[1;36m[LAB]\x1b[0m");
    }

    #[test]
    fn test_theme_uncolored_output() {
        let theme = Theme::new(false);
        assert_eq!(theme.level(), ColorLevel::None);
        assert_eq!(theme.accent("test"), "test");
        assert_eq!(theme.accent_bright("test"), "test");
        assert_eq!(theme.muted("test"), "test");
        assert_eq!(theme.border("─"), "─");
        assert_eq!(theme.success("test"), "test");
        assert_eq!(theme.warning("test"), "test");
        assert_eq!(theme.error("test"), "test");
        assert_eq!(theme.bold("test"), "test");
        assert_eq!(theme.badge("LAB"), "LAB");
        assert_eq!(theme.success_icon(), "✔");
        assert_eq!(theme.error_icon(), "✖");
        assert_eq!(theme.info_icon(), "ℹ");
        assert_eq!(theme.bullet(), "•");
        assert_eq!(theme.arrow(), "->");
    }
}
