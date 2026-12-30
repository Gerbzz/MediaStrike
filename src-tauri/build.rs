use std::{
    env, fs,
    path::{Path, PathBuf},
};

// One Rust file per upstream source. mod.rs files only declare the module tree.
fn count_ports(dir: &Path) -> usize {
    fs::read_dir(dir)
        .expect("missing vlc-rust sources")
        .map(|entry| {
            let entry = entry.expect("cannot read vlc-rust module");
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                count_ports(&path)
            } else {
                usize::from(
                    path.extension().is_some_and(|ext| ext == "rs")
                        && entry.file_name() != "mod.rs",
                )
            }
        })
        .sum()
}

fn main() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR must be set"));
    let icon_path = manifest_dir.join("../assets/branding/MediaStrike-geometric.ico");
    let ports = manifest_dir.join("../crates/vlc-rust/src/port");
    println!("cargo:rerun-if-changed={}", ports.display());
    println!("cargo:rustc-env=VLC_PORT_COUNT={}", count_ports(&ports));
    println!("cargo:rerun-if-changed={}", icon_path.display());
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("../dist").display()
    );

    let mut windows = tauri_build::WindowsAttributes::new();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        assert!(
            icon_path.is_file(),
            "missing MediaStrike Windows icon: {}",
            icon_path.display()
        );
        let escaped = icon_path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('"', "\"\"");
        // Embed both Tauri's runtime window icon (ID 32512) and Windows Explorer / verifier
        // primary group icon (ID 1) inside a single RC compilation unit so MSVC CVTRES never
        // encounters duplicate RT_ICON ordinal IDs across separate .res inputs.
        windows = windows
            .window_icon_path(&icon_path)
            .append_rc_content(format!("1 ICON \"{escaped}\"\n"));
    }

    let attrs = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(attrs).expect("failed to run tauri-build for MediaStrike");
}
