#![cfg_attr(not(debug_assertions), windows_subsystem = "console")]

use std::{env, fs, path::PathBuf, process::Command};

use windows::{
    core::{w, BOOL},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_G,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                DispatchMessageW, EnumWindows, GetMessageW, GetWindowThreadProcessId,
                ShowWindow, TranslateMessage, MSG, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL,
                WM_HOTKEY,
            },
        },
    },
};

const HOTKEY_ID: i32 = 1;
const CHATGPT_URL: &str = "https://chatgpt.com";
const WINDOW_WIDTH: &str = "900";
const WINDOW_HEIGHT: &str = "650";

unsafe extern "system" fn find_window_for_process(hwnd: HWND, result: LPARAM) -> BOOL {
    let target_pid = result.0 as u32;
    let mut window_pid = 0u32;

    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut window_pid));
    }

    if window_pid == target_pid {
        unsafe {
            *(result.0 as *mut HWND) = hwnd;
        }
        return BOOL(0);
    }

    BOOL(1)
}

fn find_owned_window(process_id: u32) -> Option<HWND> {
    let mut found = HWND::default();

    // Pass the process ID through EnumWindows' callback parameter, then
    // replace it with the matching HWND when found.
    let mut search = WindowSearch { process_id, hwnd: HWND::default() };
    unsafe {
        let _ = EnumWindows(
            Some(find_window_for_process),
            LPARAM(&mut search as *mut WindowSearch as isize),
        );
    }

    if search.hwnd.0.is_null() {
        None
    } else {
        Some(search.hwnd)
    }
}

struct WindowSearch {
    process_id: u32,
    hwnd: HWND,
}

unsafe extern "system" fn find_window_for_process(hwnd: HWND, data: LPARAM) -> BOOL {
    let search = unsafe { &mut *(data.0 as *mut WindowSearch) };
    let mut window_pid = 0u32;

    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut window_pid));
    }

    if window_pid == search.process_id {
        search.hwnd = hwnd;
        return BOOL(0);
    }

    BOOL(1)
}

fn browser_app_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    for variable in ["PROGRAMFILES(X86)", "PROGRAMFILES", "LOCALAPPDATA"] {
        if let Some(base) = env::var_os(variable) {
            let base = PathBuf::from(base);
            paths.push(base.join("Microsoft/Edge/Application/msedge.exe"));
            paths.push(base.join("Google/Chrome/Application/chrome.exe"));
        }
    }

    paths
}

fn open_chatgpt_app_window() -> Option<u32> {
    let local_app_data = env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    let profile = local_app_data.join("ChatGPTHotkey").join("BrowserProfile");
    if fs::create_dir_all(&profile).is_err() {
        return None;
    }

    // A separate browser profile gives this app its own window/process,
    // without accidentally hiding an ordinary ChatGPT browser tab.
    for browser in browser_app_paths() {
        if browser.is_file() {
            if let Ok(child) = Command::new(&browser)
                .arg(format!("--app={CHATGPT_URL}"))
                .arg(format!("--window-size={WINDOW_WIDTH},{WINDOW_HEIGHT}"))
                .arg(format!("--user-data-dir={}", profile.display()))
                .arg("--no-first-run")
                .spawn()
            {
                return Some(child.id());
            }
        }
    }

    // Fallback opens ChatGPT normally; it cannot be managed as a dedicated app window.
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("https://chatgpt.com"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }

    None
}

fn toggle_chatgpt_window(process_id: &mut Option<u32>, hidden: &mut bool) {
    if let Some(pid) = *process_id {
        if let Some(hwnd) = find_owned_window(pid) {
            unsafe {
                if *hidden {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    *hidden = false;
                } else {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    *hidden = true;
                }
            }
            return;
        }

        // The browser window was closed independently. Allow a fresh launch.
        *process_id = None;
        *hidden = false;
    }

    *process_id = open_chatgpt_app_window();
    *hidden = false;
}

fn main() -> windows::core::Result<()> {
    unsafe {
        RegisterHotKey(
            None,
            HOTKEY_ID,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_G.0 as u32,
        )?;

        println!("ChatGPT Hotkey is running.");
        println!("Press Ctrl + Alt + G to show or hide its dedicated ChatGPT window.");
        println!("Press Ctrl + C in this window to quit.");

        let mut message = MSG::default();
        let mut chatgpt_process_id: Option<u32> = None;
        let mut chatgpt_hidden = false;

        loop {
            let result = GetMessageW(&mut message, None, 0, 0);

            if result.0 == -1 {
                let _ = UnregisterHotKey(None, HOTKEY_ID);
                return Err(windows::core::Error::from_win32());
            }

            if result.0 == 0 {
                break;
            }

            if message.message == WM_HOTKEY && message.wParam == WPARAM(HOTKEY_ID as usize) {
                toggle_chatgpt_window(&mut chatgpt_process_id, &mut chatgpt_hidden);
            }

            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnregisterHotKey(None, HOTKEY_ID);
    }

    Ok(())
}
