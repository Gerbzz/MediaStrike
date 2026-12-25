<p align="center">
  <img src="assets/branding/MediaStrike-geometric.svg" alt="MediaStrike: an open viewing plane with a forward play cutout" width="160" height="160">
</p>

<p align="center">
  <a href="https://prowebdevsolutions.com"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/PWDS-logo-orange.svg">
    <img src="assets/branding/PWDS-logo.png" alt="PWDS company logo" width="120">
  </picture></a>
</p>
<p align="center"><strong>Published by PWDS</strong></p>

<h1 align="center">MediaStrike</h1>

**Press play on media you already have.** MediaStrike is a dark-studio Windows desktop player and local clip screening deck for video and audio files in the PWDS Strike suite. Open files, drop media onto the stage, browse a local folder, or pass paths when launching.

## Architecture (v0.2.0 Modernization)

- **Desktop Shell (`src-tauri/`):** Tauri 2 native Windows host (`com.pwds.mediastrike`) with zero-copy `asset://` local media streaming, hardware-accelerated WebView2 D3D11VA/NVDEC video & audio decoding, isolated `%APPDATA%\MediaStrike\session.json` state, and embedded multiresolution `MediaStrike-geometric.ico`.
- **Studio Frontend (`ui/`):** React 19 + TypeScript dark-studio workspace (`#111318` / `#181b22` surfaces with `#f97316` Strike orange accent), drag-resizable **Browser**, **Stream Inspector**, and **Session Queue** panels, full-width precision scrubbing timeline with hover timecode preview, **A–B loop** brackets, **timecode bookmarks**, frame-step (`.`), playback speed presets (`0.5×`–`2.0×`), `.srt` / `.vtt` caption overlay with sync offset (`±0.1s`), audio spectrum stage, Focus theater view (`F11`), and full keyboard shortcut modal (`?`).
- **Pure-Rust Core (`crates/mediastrike-core/`):** Edition 2024 Rust library providing the 1,000-item `MediaQueue` (`RepeatMode` Off / All / One, reorder & remove), bounded local folder scanner (`scan_media_folder`), canonical path identity matching, pure-Rust `.srt` / `.vtt` subtitle parser & WebVTT converter, `ffprobe` stream metadata prober, CLI launch argument parser, and an optional `--features gstreamer` `playbin3` backend preserved for GStreamer workflows.

[How to run](#run-from-source) · [Project guide](PROJECT.md) · [Attribution](ATTRIBUTION.md) · [Verification](VERIFY.md) · [Original artwork](assets/branding)

## Studio Features

- **Resizable 3-pane dark-studio layout:** Toggle or drag-resize the left **Browser / Inspector** drawer (`Ctrl+B` / `Ctrl+I`) and right **Session Queue** drawer (`Ctrl+Q`), or press `F11` for distraction-free **Focus view**.
- **Precision scrubbing & clip review:** Full-width timeline with buffered range, hover timecode tooltip, **A–B loop** pins (`[` / `]` / `\`), **timecode bookmarks** (`B`), `±5s` seek (`←`/`→` or `J`/`L`), and single-frame advance (`.`).
- **Session queue & folder browser:** Queue up to 1,000 local video/audio files, filter instantaneously (`Esc` clears filter without firing playback keys), reorder or remove tracks, and browse local media directories sorted `A–Z` or `Z–A`.
- **Subtitles & sync control:** Load external `.srt` or `.vtt` caption files (via menu, drag-and-drop, or `--subtitle`), extract embedded subtitle streams when `ffmpeg` is available, and fine-tune caption sync (`−0.1s` / `+0.1s`).

## Run from source

Prerequisites: **Node.js 22+** and **Rust 1.85+ (edition 2024)** on Windows 10/11. Optional `ffmpeg` / `ffprobe` on `PATH` enriches codec stream telemetry and embedded MKV/MP4 subtitle extraction.

```powershell
npm.cmd install
npm.cmd test
npm.cmd run build
npx.cmd tauri dev
```

To build a release Windows desktop bundle:

```powershell
npx.cmd tauri build
```

Launch arguments remain supported on the packaged `MediaStrike.exe` release executable (and the `playstrike.exe` Cargo binary target):

```powershell
MediaStrike.exe path\to\first.mp4 path\to\second.mp4
MediaStrike.exe path\to\clip.mp4 --subtitle path\to\captions.srt
MediaStrike.exe path\to\clip.mp4 --focus-view
```

## PWDS brand artwork

The company mark in this masthead is the existing [official PWDS logo](https://github.com/Gerbzz/PWDS-Website/blob/main/public/prowebdevsolutions-logo.png), with the [official orange display asset](https://prowebdevsolutions.com/images/prowebdevsolutions-logo-orange.svg) for dark backgrounds. The geometric playback mark above it (`assets/branding/MediaStrike-geometric.svg`) is original Strike suite vector artwork.
