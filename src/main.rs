#![cfg_attr(not(debug_assertions), windows_subsystem = "console")]

use std::{env, path::PathBuf, process::Command};

use windows::{
    core::w,
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_G,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                DispatchMessageW, EnumWindows, GetMessageW, GetWindowTextLengthW,
                GetWindowTextW, IsWindowVisible, PostMessageW, TranslateMessage, MSG,
                WM_CLOSE, WM_HOTKEY, SW_SHOWNORMAL,
            },
        },
    },
};

const HOTKEY_ID: i32 = 1;
const CHATGPT_URL: &str = "https://chatgpt.com";
const WINDOW_WIDTH: &str = "900";
const WINDOW_HEIGHT: &str = "650";

unsafe extern "system" fn find_chatgpt_window(hwnd: HWND, result: LPARAM) -> BOOL {
    if !unsafe { IsWindowVisible(hwnd).as_bool() } {
        return BOOL(1);
    }

    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return BOOL(1);
    }

    let mut title = vec![0u16; (length + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut title) };
    if copied <= 0 {
        return BOOL(1);
    }

    let title = String::from_utf16_lossy(&title[..copied as usize]);
    if title.to_lowercase().contains("chatgpt") {
        unsafe {
            *(result.0 as *mut HWND) = hwnd;
        }
        return BOOL(0);
    }

    BOOL(1)
}

fn close_chatgpt_window_if_open() -> bool {
    let mut hwnd = HWND::default();

    unsafe {
        let _ = EnumWindows(
            Some(find_chatgpt_window),
            LPARAM(&mut hwnd as *mut HWND as isize),
        );

        if hwnd.0 != std::ptr::null_mut() {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            return true;
        }
    }

    false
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

fn open_chatgpt_app_window() {
    // Open a compact standalone window without browser tabs or an address bar.
    for browser in browser_app_paths() {
        if browser.is_file() {
            if Command::new(&browser)
                .arg(format!("--app={CHATGPT_URL}"))
                .arg(format!("--window-size={WINDOW_WIDTH},{WINDOW_HEIGHT}"))
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }

    // Fallback for systems without Edge or Chrome at the usual install paths.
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
}

fn toggle_chatgpt_window() {
    if !close_chatgpt_window_if_open() {
        open_chatgpt_app_window();
    }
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
        println!("Press Ctrl + Alt + G to open or close the compact ChatGPT window.");
        println!("Press Ctrl + C in this window to quit.");

        let mut message = MSG::default();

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
                toggle_chatgpt_window();
            }

            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnregisterHotKey(None, HOTKEY_ID);
    }

    Ok(())
}
