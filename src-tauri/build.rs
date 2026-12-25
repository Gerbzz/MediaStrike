#[path = "../build_support/windows_icon.rs"]
mod windows_icon;

fn main() {
    windows_icon::embed("../assets/branding/MediaStrike-geometric.ico", "playstrike");
    tauri_build::build();
}
