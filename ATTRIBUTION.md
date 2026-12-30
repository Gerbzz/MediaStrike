# Attribution & Provenance

## First-Party Code & Original Branding

- **MediaStrike** (`crates/mediastrike-core`, `src-tauri`, `ui/`, `tests/`, `build_support/`) is first-party source published by **PWDS (ProWebDevSolutions)** under the [MIT License](LICENSE).
- **Geometric App Identity (`assets/branding/MediaStrike-geometric.*`):** Original clean-room vector geometry created for the PWDS Strike family (`GEOMETRIC-IDENTITY.md`).
- **Publisher Marks (`assets/branding/PWDS-logo*`):** Official ProWebDevSolutions publisher brand marks; retained under PWDS brand usage terms.
- **Historical Artwork (`assets/branding/playstrike-lyrebird-*`):** Preserved unmodified at original paths for historical provenance verification (`tools/verify_geometric_identity.py`).

## Open-Source Runtime & Build Dependencies

- **Tauri v2 (`tauri`, `tauri-build`, `tauri-plugin-dialog`):** Apache-2.0 OR MIT.
- **React 19 (`react`, `react-dom`) & Vite:** MIT.
- The [vlc-rust](crates/vlc-rust/Cargo.toml) port of VideoLAN VLC declares LGPL-2.1-or-later. Its source modules include upstream provenance.
- [hls.js](https://github.com/video-dev/hls.js) provides the optional HLS playback client under Apache-2.0.
- **Serde (`serde`, `serde_json`):** Apache-2.0 OR MIT.
- **Optional Media Inspection (`ffprobe` / `ffmpeg`, external subprocess if installed):** Invoked out-of-process only when available on the user's system; no FFmpeg or GStreamer binaries are bundled in this source repository.
- **Optional Legacy GStreamer Backend (`crates/mediastrike-core --features gstreamer`):** Uses Rust `gstreamer` bindings (MIT/Apache-2.0); linking or distributing GStreamer plugins requires plugin-level LGPL/GPL license compliance.
