# ChatGPT Hotkey (Rust)

A tiny Windows app that runs in the background and opens **https://chatgpt.com** in your default browser when you press:

## Shortcut

**Ctrl + Alt + G**

The shortcut is global, so it works while another application is focused. If the shortcut is already registered by another app, Windows will report an error when this app starts.

## Build

1. Install [Rust](https://www.rust-lang.org/tools/install) with the MSVC toolchain.
2. Open a terminal in this repository.
3. Build the release executable:

   ```powershell
   cargo build --release
   ```

4. Run:

   ```powershell
   .\target\release\chatgpt-hotkey.exe
   ```

Keep the app running while you want the shortcut active. Close its console window (or press Ctrl+C) to stop it.

## Notes

- Windows 10/11.
- Opens ChatGPT in your default browser; it does not embed a browser or store login credentials.
- No API key is needed.
- The shortcut is currently fixed to Ctrl + Alt + G.
