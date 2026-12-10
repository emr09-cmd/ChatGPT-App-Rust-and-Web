//! Launching the dedicated browser app window and finding it afterwards.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowRect,
        GetWindowThreadProcessId, IsWindowVisible,
    },
};

use crate::config::{BrowserChoice, Settings};

/// Every Chromium-based browser uses this class for its top-level windows.
const CHROMIUM_WINDOW_CLASS: &str = "Chrome_WidgetWin_1";
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Edge,
    Chrome,
    Brave,
}

/// Auto order. Edge is last: it is only used when nothing else is installed.
const ALL_KINDS: [Kind; 3] = [Kind::Chrome, Kind::Brave, Kind::Edge];

impl Kind {
    fn relative_path(self) -> &'static str {
        match self {
            Kind::Edge => r"Microsoft\Edge\Application\msedge.exe",
            Kind::Chrome => r"Google\Chrome\Application\chrome.exe",
            Kind::Brave => r"BraveSoftware\Brave-Browser\Application\brave.exe",
        }
    }

    fn locate(self) -> Option<PathBuf> {
        ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(env::var_os)
            .map(|base| PathBuf::from(base).join(self.relative_path()))
            .find(|path| path.is_file())
    }
}

pub struct Browser {
    pub exe: PathBuf,
    /// Folder name for this browser's private profile. Different browsers
    /// cannot share one profile folder.
    profile_name: String,
}

/// Finds the browser to use. Returns an error message describing what is
/// missing when nothing usable is installed.
pub fn find(choice: &BrowserChoice) -> Result<Browser, String> {
    let from_kind = |kind: Kind| {
        kind.locate().map(|exe| Browser {
            exe,
            // Edge keeps the original folder name so existing logins survive.
            profile_name: match kind {
                Kind::Edge => "BrowserProfile".to_string(),
                Kind::Chrome => "BrowserProfile-Chrome".to_string(),
                Kind::Brave => "BrowserProfile-Brave".to_string(),
            },
        })
    };

    match choice {
        BrowserChoice::Auto => ALL_KINDS
            .into_iter()
            .find_map(from_kind)
            .ok_or_else(|| "Microsoft Edge, Google Chrome or Brave is needed for the ChatGPT window.".to_string()),
        BrowserChoice::Edge => from_kind(Kind::Edge).ok_or_else(|| "Microsoft Edge was not found.".to_string()),
        BrowserChoice::Chrome => from_kind(Kind::Chrome).ok_or_else(|| "Google Chrome was not found.".to_string()),
        BrowserChoice::Brave => from_kind(Kind::Brave).ok_or_else(|| "Brave was not found.".to_string()),
        BrowserChoice::Path(path) => {
            if path.is_file() {
                let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let safe: String =
                    stem.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
                Ok(Browser { exe: path.clone(), profile_name: format!("BrowserProfile-{safe}") })
            } else {
                Err(format!("The browser in settings was not found: {}", path.display()))
            }
        }
    }
}

/// A browser launch that is waiting for its window to appear.
pub struct Launch {
    child: Child,
    existing: Vec<HWND>,
    started: Instant,
}

/// `offscreen` starts the window far outside the screen so a pre-warmed
/// browser does not flash before it is hidden.
pub fn launch(browser: &Browser, settings: &Settings, data_dir: &Path, offscreen: bool) -> io::Result<Launch> {
    let profile = data_dir.join(&browser.profile_name);
    fs::create_dir_all(&profile)?;

    // Remember the browser windows that already exist so the new one can be
    // told apart from them.
    let existing = chromium_windows();

    // The hotkey press gives this process permission to bring a window to the
    // front; pass that permission on so the new window is not stuck behind.
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }

    let mut command = Command::new(&browser.exe);
    command
        .arg(format!("--app={}", settings.url))
        .arg(format!("--window-size={},{}", settings.width, settings.height))
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        // Keep the page responsive while the window is hidden or covered,
        // so showing it again is instant.
        .arg("--disable-renderer-backgrounding")
        .arg("--disable-backgrounding-occluded-windows");
    if offscreen {
        command.arg("--window-position=-32000,-32000");
    }
    let child = command.spawn()?;

    Ok(Launch { child, existing, started: Instant::now() })
}

impl Launch {
    /// Returns the new app window once it is visible.
    pub fn poll(&mut self) -> Option<HWND> {
        let pid = self.child.id();
        // If the launched process already exited, it handed the request to a
        // browser instance that was already running with this profile, so the
        // window belongs to a different process ID.
        let handed_off = matches!(self.child.try_wait(), Ok(Some(_)));
        let mut fallback = None;

        for hwnd in chromium_windows() {
            if self.existing.contains(&hwnd) || !is_plausible_app_window(hwnd) {
                continue;
            }
            if window_process_id(hwnd) == pid {
                return Some(hwnd);
            }
            if handed_off && fallback.is_none() {
                fallback = Some(hwnd);
            }
        }

        fallback
    }

    pub fn timed_out(&self) -> bool {
        self.started.elapsed() > LAUNCH_TIMEOUT
    }
}

fn window_process_id(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid
}

fn is_plausible_app_window(hwnd: HWND) -> bool {
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return false;
        }
        rect.right - rect.left >= 200 && rect.bottom - rect.top >= 150
    }
}

/// All unowned top-level windows created by Chromium-based browsers,
/// visible or not.
fn chromium_windows() -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    unsafe {
        EnumWindows(Some(collect_chromium_window), &mut found as *mut Vec<HWND> as LPARAM);
    }
    found
}

unsafe extern "system" fn collect_chromium_window(hwnd: HWND, data: LPARAM) -> i32 {
    let found = unsafe { &mut *(data as *mut Vec<HWND>) };
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };

    if length > 0
        && String::from_utf16_lossy(&class[..length as usize]) == CHROMIUM_WINDOW_CLASS
        && unsafe { GetWindow(hwnd, GW_OWNER) }.is_null()
    {
        found.push(hwnd);
    }

    1 // keep enumerating
}
