#![cfg_attr(not(debug_assertions), windows_subsystem = "console")]

use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, WPARAM},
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

fn main() -> windows::core::Result<()> {
    // Ctrl + Alt + G opens ChatGPT in the system's default browser.
    unsafe {
        RegisterHotKey(
            None,
            HOTKEY_ID,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            VK_G.0 as u32,
        )?;

        println!("ChatGPT Hotkey is running.");
        println!("Press Ctrl + Alt + G to open {CHATGPT_URL}.");
        println!("Press Ctrl + C in this window to quit.");

        let mut message = MSG::default();

        loop {
            let result = GetMessageW(&mut message, HWND::default(), 0, 0);

            if result.0 == -1 {
                let _ = UnregisterHotKey(None, HOTKEY_ID);
                return Err(windows::core::Error::from_win32());
            }

            if result.0 == 0 {
                break;
            }

            if message.message == WM_HOTKEY && message.wParam == WPARAM(HOTKEY_ID as usize) {
                let _ = ShellExecuteW(
                    None,
                    w!("open"),
                    w!("https://chatgpt.com"),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }

            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnregisterHotKey(None, HOTKEY_ID);
    }

    Ok(())
}
