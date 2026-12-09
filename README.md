# ChatGPT Hotkey (Rust)

A tiny Windows tray app that gives ChatGPT its own window and lets you show or hide it from anywhere with a global shortcut.

**Default shortcut: Ctrl + Alt + G**

- Window hidden → it pops up and takes focus.
- Window open but behind other windows → it comes to the front.
- Window in front → it hides (the conversation keeps its place).

## Features

- **Runs in the system tray**, with no console window. Left-click the icon to show or hide ChatGPT. Right-click it for the menu.
- **Dedicated ChatGPT window.** ChatGPT opens as an app window in Edge, Chrome or Brave, using a separate profile, so your normal browser tabs are never hidden. You stay logged in between runs.
- **Configurable shortcut**, window size, URL and browser. Changes apply as soon as you save the settings file.
- **Start with Windows**, toggled from the tray menu.
- **Optional hide-on-focus-loss**, a drop-down style where clicking anywhere else hides ChatGPT.
- **Optional always-on-top.**
- **Single instance.** Starting the app again (for example from a pinned shortcut) toggles the window instead of starting a second copy.
- Clear tray notifications if the shortcut is already taken by another app or the settings contain mistakes.
- Restores a hidden ChatGPT window when you quit, so no invisible browser is left running.

## Settings

Right-click the tray icon and choose **Edit settings...**. The file lives at `%APPDATA%\ChatGPTHotkey\settings.ini`:

```ini
# Combine Ctrl, Alt, Shift and Win with one key, e.g.
#   Ctrl+Alt+G   Ctrl+Shift+Space   Win+Alt+C   Alt+`   F9
hotkey = Ctrl+Alt+G

url = https://chatgpt.com
width = 900
height = 650

# auto, edge, chrome, brave, or a full path to a Chromium-based browser .exe
browser = auto

hide_on_focus_loss = false
always_on_top = false
```

Supported keys are A–Z, 0–9, F1–F24, Num0–Num9, Space, Enter, Tab, Esc, Backspace, Insert, Delete, Home, End, PageUp, PageDown, the arrow keys, and `` ` - = [ ] ; ' , . / \ ``.

Tip: `url = https://chatgpt.com/?temporary-chat=true` opens temporary chats by default.

## Install

Download `chatgpt-hotkey.exe` from the latest [release](../../releases) and run it. To start it automatically, right-click the tray icon and choose **Start with Windows**.

## Build

1. Install [Rust](https://www.rust-lang.org/tools/install) with the MSVC toolchain.
2. Build:

   ```powershell
   cargo build --release
   ```

3. Run `.\target\release\chatgpt-hotkey.exe`.

Debug builds (`cargo run`) keep a console window for troubleshooting. Run the tests with `cargo test`.

## Notes

- Windows 10/11.
- Needs Microsoft Edge (preinstalled on Windows), Google Chrome or Brave for the dedicated window. Without one of them, ChatGPT opens in your default browser instead. That window works normally, but the shortcut can't hide it.
- Nothing is sent anywhere by this app and no API key is needed. Your ChatGPT login is stored by the browser in `%LOCALAPPDATA%\ChatGPTHotkey\`.
