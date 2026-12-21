use std::fmt::Write as _;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    // Embeds the app icon, manifest and version info (used for the .exe, the tray icon and the file's Properties).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
        let out = std::env::var("OUT_DIR").expect("OUT_DIR is not set");
        let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is not set");
        let mut numbers = version.split(['.', '-', '+']).map(|part| part.parse::<u16>().unwrap_or(0));
        let mut next = || numbers.next().unwrap_or(0);
        let (major, minor, patch) = (next(), next(), next());

        let mut rc = String::new();
        let dir = dir.replace('\\', "/");
        writeln!(rc, "1 ICON \"{dir}/assets/app.ico\"").unwrap();
        writeln!(rc, "1 24 \"{dir}/assets/app.manifest\"").unwrap();
        writeln!(
            rc,
            "1 VERSIONINFO\nFILEVERSION {major},{minor},{patch},0\nPRODUCTVERSION {major},{minor},{patch},0\n\
             BEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904B0\"\n  BEGIN\n\
             \x20  VALUE \"FileDescription\", \"ChatGPT Hotkey\"\n\
             \x20  VALUE \"ProductName\", \"ChatGPT Hotkey\"\n\
             \x20  VALUE \"FileVersion\", \"{version}\"\n\
             \x20  VALUE \"ProductVersion\", \"{version}\"\n\
             \x20  VALUE \"OriginalFilename\", \"chatgpt-hotkey.exe\"\n  END\n END\n\
             \x20BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND"
        )
        .unwrap();
        let path = format!("{}/app.rc", out.replace('\\', "/"));
        std::fs::write(&path, rc).expect("failed to write app.rc");
        embed_resource::compile(&path, embed_resource::NONE).manifest_optional().expect("failed to compile app.rc");
    }
}
