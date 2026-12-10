//! Settings file handling and hotkey parsing.
//!
//! This module is plain Rust with no Windows API calls, so it can be unit
//! tested on any platform.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+G";
pub const DEFAULT_URL: &str = "https://chatgpt.com";
pub const DEFAULT_WIDTH: u32 = 900;
pub const DEFAULT_HEIGHT: u32 = 650;

pub const DEFAULT_FILE: &str = r#"# ChatGPT Hotkey settings
# Changes are picked up automatically a moment after you save this file.

# Global shortcut. Combine Ctrl, Alt, Shift and Win with one key, e.g.
#   Ctrl+Alt+G   Ctrl+Shift+Space   Win+Alt+C   Alt+`   F9
hotkey = Ctrl+Alt+G

# Page to open in the dedicated window.
url = https://chatgpt.com

# Size of the window the first time it opens.
width = 900
height = 650

# Browser used for the dedicated window: auto, chrome, brave, edge,
# or a full path to a Chromium-based browser .exe.
# auto tries Chrome, then Brave, and uses Edge only if neither is installed.
browser = auto

# Start the browser hidden when this app starts, so the shortcut shows ChatGPT
# instantly instead of waiting for a browser to launch.
prewarm = true

# Hide the window automatically when you click somewhere else.
hide_on_focus_loss = false

# Keep the window above other windows while it is shown.
always_on_top = false
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
}

/// Named keys. The first entry for a virtual-key code is its display name.
const NAMED_KEYS: &[(&str, u32)] = &[
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Return", 0x0D),
    ("Tab", 0x09),
    ("Esc", 0x1B),
    ("Escape", 0x1B),
    ("Backspace", 0x08),
    ("Insert", 0x2D),
    ("Ins", 0x2D),
    ("Delete", 0x2E),
    ("Del", 0x2E),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PgUp", 0x21),
    ("PageDown", 0x22),
    ("PgDn", 0x22),
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Pause", 0x13),
    ("PrintScreen", 0x2C),
    ("`", 0xC0),
    ("Backtick", 0xC0),
    ("-", 0xBD),
    ("Minus", 0xBD),
    ("=", 0xBB),
    ("Equals", 0xBB),
    ("[", 0xDB),
    ("]", 0xDD),
    (";", 0xBA),
    ("'", 0xDE),
    (",", 0xBC),
    ("Comma", 0xBC),
    (".", 0xBE),
    ("Period", 0xBE),
    ("/", 0xBF),
    ("Slash", 0xBF),
    ("\\", 0xDC),
    ("Backslash", 0xDC),
];

fn key_from_name(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    let bytes = upper.as_bytes();

    if bytes.len() == 1 && (bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit()) {
        return Some(bytes[0] as u32);
    }

    if let Some(number) = upper.strip_prefix('F')
        && let Ok(n) = number.parse::<u32>()
        && (1..=24).contains(&n)
    {
        return Some(0x70 + n - 1);
    }

    if let Some(number) = upper.strip_prefix("NUM")
        && let Ok(n) = number.parse::<u32>()
        && n <= 9
    {
        return Some(0x60 + n);
    }

    NAMED_KEYS.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|&(_, vk)| vk)
}

fn key_display(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        _ => NAMED_KEYS
            .iter()
            .find(|&&(_, code)| code == vk)
            .map(|(name, _)| (*name).to_string())
            .unwrap_or_else(|| format!("0x{vk:02X}")),
    }
}

impl Hotkey {
    pub fn parse(text: &str) -> Result<Hotkey, String> {
        let mut modifiers = 0;
        let mut vk = None;

        // A trailing "+" means the plus key itself is not supported, so a
        // simple split is fine; empty parts are rejected below.
        for raw in text.split('+') {
            let part = raw.trim();
            if part.is_empty() {
                return Err(format!("\"{text}\" is not a valid shortcut."));
            }

            let modifier = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => Some(MOD_CONTROL),
                "alt" => Some(MOD_ALT),
                "shift" => Some(MOD_SHIFT),
                "win" | "windows" | "super" | "meta" => Some(MOD_WIN),
                _ => None,
            };

            if let Some(modifier) = modifier {
                modifiers |= modifier;
                continue;
            }

            if vk.is_some() {
                return Err(format!("\"{text}\" has more than one non-modifier key."));
            }

            vk = Some(key_from_name(part).ok_or_else(|| format!("Unknown key \"{part}\" in \"{text}\"."))?);
        }

        let vk = vk.ok_or_else(|| format!("\"{text}\" has no key, only modifiers."))?;
        let is_function_key = (0x70..=0x87).contains(&vk);

        if modifiers == 0 && !is_function_key {
            return Err(format!("\"{text}\" needs at least one of Ctrl, Alt, Shift or Win (only F1-F24 work alone)."));
        }

        if modifiers == MOD_SHIFT && !is_function_key {
            return Err(format!("\"{text}\" would block normal typing. Add Ctrl, Alt or Win."));
        }

        Ok(Hotkey { modifiers, vk })
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.modifiers & MOD_CONTROL != 0 {
            parts.push("Ctrl".to_string());
        }
        if self.modifiers & MOD_ALT != 0 {
            parts.push("Alt".to_string());
        }
        if self.modifiers & MOD_SHIFT != 0 {
            parts.push("Shift".to_string());
        }
        if self.modifiers & MOD_WIN != 0 {
            parts.push("Win".to_string());
        }
        parts.push(key_display(self.vk));
        parts.join("+")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserChoice {
    Auto,
    Edge,
    Chrome,
    Brave,
    Path(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub hotkey: Hotkey,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub browser: BrowserChoice,
    pub prewarm: bool,
    pub hide_on_focus_loss: bool,
    pub always_on_top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: Hotkey::parse(DEFAULT_HOTKEY).expect("default hotkey is valid"),
            url: DEFAULT_URL.to_string(),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            browser: BrowserChoice::Auto,
            prewarm: true,
            hide_on_focus_loss: false,
            always_on_top: false,
        }
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

fn parse_size(value: &str, min: u32, max: u32) -> Option<u32> {
    value.parse::<u32>().ok().filter(|n| (min..=max).contains(n))
}

/// Parses settings text. Invalid lines fall back to defaults and produce a
/// human-readable warning instead of failing.
pub fn parse(text: &str) -> (Settings, Vec<String>) {
    let mut settings = Settings::default();
    let mut warnings = Vec::new();

    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            warnings.push(format!("Line {}: expected \"name = value\".", index + 1));
            continue;
        };

        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().trim_matches('"').trim();

        match key.as_str() {
            "hotkey" => match Hotkey::parse(value) {
                Ok(hotkey) => settings.hotkey = hotkey,
                Err(error) => warnings.push(format!("{error} Using {DEFAULT_HOTKEY}.")),
            },
            "url" => {
                let lower = value.to_ascii_lowercase();
                if lower.starts_with("https://") || lower.starts_with("http://") {
                    settings.url = value.to_string();
                } else {
                    warnings.push(format!("url must start with https://. Using {DEFAULT_URL}."));
                }
            }
            "width" => match parse_size(value, 320, 8000) {
                Some(width) => settings.width = width,
                None => warnings.push(format!("width must be 320-8000. Using {DEFAULT_WIDTH}.")),
            },
            "height" => match parse_size(value, 240, 8000) {
                Some(height) => settings.height = height,
                None => warnings.push(format!("height must be 240-8000. Using {DEFAULT_HEIGHT}.")),
            },
            "browser" => {
                settings.browser = match value.to_ascii_lowercase().as_str() {
                    "" | "auto" => BrowserChoice::Auto,
                    "edge" | "msedge" => BrowserChoice::Edge,
                    "chrome" | "googlechrome" => BrowserChoice::Chrome,
                    "brave" => BrowserChoice::Brave,
                    _ => BrowserChoice::Path(PathBuf::from(value)),
                }
            }
            "prewarm" => match parse_bool(value) {
                Some(flag) => settings.prewarm = flag,
                None => warnings.push("prewarm must be true or false.".to_string()),
            },
            "hide_on_focus_loss" => match parse_bool(value) {
                Some(flag) => settings.hide_on_focus_loss = flag,
                None => warnings.push("hide_on_focus_loss must be true or false.".to_string()),
            },
            "always_on_top" => match parse_bool(value) {
                Some(flag) => settings.always_on_top = flag,
                None => warnings.push("always_on_top must be true or false.".to_string()),
            },
            other => warnings.push(format!("Unknown setting \"{other}\" ignored.")),
        }
    }

    (settings, warnings)
}

/// `%APPDATA%\ChatGPTHotkey\settings.ini`
pub fn settings_path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|base| PathBuf::from(base).join("ChatGPTHotkey").join("settings.ini"))
}

/// `%LOCALAPPDATA%\ChatGPTHotkey`
pub fn local_data_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("ChatGPTHotkey"))
}

pub struct Loaded {
    pub settings: Settings,
    pub warnings: Vec<String>,
    pub created: bool,
}

/// Loads the settings file, creating it with defaults when it does not exist.
pub fn load_or_create(path: &Path) -> Result<Loaded, String> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        }
        fs::write(path, DEFAULT_FILE.replace('\n', "\r\n"))
            .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
        return Ok(Loaded { settings: Settings::default(), warnings: Vec::new(), created: true });
    }

    let text = fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let (settings, warnings) = parse(text);
    Ok(Loaded { settings, warnings, created: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_parses_cleanly() {
        let (settings, warnings) = parse(DEFAULT_FILE);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn parses_common_hotkeys() {
        let hk = Hotkey::parse("Ctrl+Alt+G").unwrap();
        assert_eq!(hk, Hotkey { modifiers: MOD_CONTROL | MOD_ALT, vk: b'G' as u32 });

        let hk = Hotkey::parse(" ctrl + shift + space ").unwrap();
        assert_eq!(hk, Hotkey { modifiers: MOD_CONTROL | MOD_SHIFT, vk: 0x20 });
        assert_eq!(hk.display(), "Ctrl+Shift+Space");

        assert_eq!(Hotkey::parse("Win+Alt+`").unwrap().display(), "Alt+Win+`");
        assert_eq!(Hotkey::parse("F9").unwrap(), Hotkey { modifiers: 0, vk: 0x78 });
        assert_eq!(Hotkey::parse("alt+f12").unwrap().display(), "Alt+F12");
        assert_eq!(Hotkey::parse("Ctrl+Alt+7").unwrap().vk, b'7' as u32);
        assert_eq!(Hotkey::parse("Ctrl+Num5").unwrap().display(), "Ctrl+Num5");
        assert_eq!(Hotkey::parse("Ctrl+PgDn").unwrap().display(), "Ctrl+PageDown");
    }

    #[test]
    fn rejects_bad_hotkeys() {
        for bad in ["", "G", "Shift+G", "Ctrl+Alt", "Ctrl+G+H", "Ctrl+Banana", "Ctrl++", "Ctrl+F25"] {
            assert!(Hotkey::parse(bad).is_err(), "{bad} should fail");
        }
    }

    #[test]
    fn invalid_values_fall_back_with_warnings() {
        let (settings, warnings) = parse(
            "hotkey = Shift+A\nurl = chatgpt.com\nwidth = 10\nhide_on_focus_loss = maybe\nmystery = 1\nnonsense\n",
        );
        assert_eq!(settings, Settings::default());
        assert_eq!(warnings.len(), 6, "{warnings:?}");
    }

    #[test]
    fn reads_all_settings() {
        let (settings, warnings) = parse(
            "# comment\r\nhotkey=Win+Shift+C\r\nurl = \"https://chatgpt.com/?temporary-chat=true\"\r\n\
             width=1200\r\nheight=800\r\nbrowser = chrome\r\nprewarm = no\r\nhide_on_focus_loss = yes\r\nalways_on_top=on\r\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(settings.hotkey.display(), "Shift+Win+C");
        assert_eq!(settings.url, "https://chatgpt.com/?temporary-chat=true");
        assert_eq!((settings.width, settings.height), (1200, 800));
        assert_eq!(settings.browser, BrowserChoice::Chrome);
        assert!(!settings.prewarm && settings.hide_on_focus_loss && settings.always_on_top);

        let (settings, _) = parse(r"browser = C:\Apps\Vivaldi\vivaldi.exe");
        assert_eq!(settings.browser, BrowserChoice::Path(PathBuf::from(r"C:\Apps\Vivaldi\vivaldi.exe")));
    }
}
