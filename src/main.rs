#![cfg_attr(not(debug_assertions), windows_subsystem = "console")]

use std::{env, path::PathBuf, process::Command};

use windows::{
    core::w,
    Win32::{
        Foundation::WPARAM,
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_G,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                DispatchMessageW, GetMessageW, TranslateMessage, MSG, WM_HOTKEY, SW_SHOWNORMAL,
            },
        },
    },
};

const HOTKEY_ID: i32 = 1;
const CHATGPT_URL: &str = "https://chatgpt.com";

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
    // Prefer Edge, then Chrome. Their --app mode opens a standalone window
    // without the normal tabs and address bar.
    for browser in browser_app_paths() {
        if browser.is_file() {
            if Command::new(&browser)
                .arg(format!("--app={CHATGPT_URL}"))
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }

    // Fallback for systems without Edge or Chrome at the usual install paths.
    // This opens ChatGPT in the default browser.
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

fn main() -> windows::core::Result<()> {
    unsafe {
        RegisterHotKey(
            None,
            HOTKEY_ID,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_G.0 as u32,
        )?;

        println!("ChatGPT Hotkey is running.");
        println!("Press Ctrl + Alt + G to open ChatGPT in an app-style window.");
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
                open_chatgpt_app_window();
            }

            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnregisterHotKey(None, HOTKEY_ID);
    }

    Ok(())
}
