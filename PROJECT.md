# PROJECT.md — MediaStrike

- **Application:** MediaStrike
- **Repository:** `Gerbzz/MediaStrike`
- **Suite:** PWDS Strike Suite (`com.pwds.mediastrike`, Bucket B Custom Application)
- **Category:** Video & Audio Playback (`AudioVideo`, `Player`)
- **UI Theme:** PWDS 2026 Dark-Studio (`pwds-dark-studio`)
- **Stack:** Tauri 2 (`tauri` `2.13`, `protocol-asset`, `tauri-plugin-dialog`) + React 19 + TypeScript 5.9 + Vite 7 + First-Party Rust (`edition = "2024"`, `crates/mediastrike-core`)

---

## 1. Scope & Architecture

MediaStrike is a native Windows dark-studio desktop media player and local clip screening studio for video and audio files in the **PWDS Strike** suite. It combines zero-copy `asset://` local media streaming and hardware-accelerated WebView2 D3D11VA/NVDEC decoding with a deterministic pure-Rust session queue, folder browser, stream prober, and subtitle engine.

| Layer / Path | Responsibility |
| --- | --- |
| `crates/mediastrike-core/` | Pure-Rust (`edition = "2024"`) core library: 1,000-item `MediaQueue` (`RepeatMode` `Off` / `All` / `One`, move/remove/clear with active-track preservation), bounded `scan_media_folder` directory scanner (10,000-entry guard), canonical path identity matching, `.srt` / `.vtt` subtitle parser and WebVTT converter with sync offsets, `ffprobe` stream metadata parser, CLI launch argument parser (`--subtitle`, `--focus-view`, `--capture`), isolated `%APPDATA%\MediaStrike` path resolution (`MEDIASTRIKE_CONFIG_DIR` override), and optional `--features gstreamer` `playbin3` backend (`gst_player.rs`). |
| `src-tauri/` | Tauri 2 Windows desktop host (`com.pwds.mediastrike`): 14 typed IPC commands (`get_launch_state`, `enqueue_paths`, `open_or_select_path`, `queue_select`, `queue_step`, `queue_remove`, `queue_move`, `queue_clear`, `queue_cycle_repeat`, `scan_folder`, `probe_media`, `load_subtitle_file`, `extract_embedded_subtitle`, `save_session_prefs`), atomic `%APPDATA%\MediaStrike\session.json` persistence, `CREATE_NO_WINDOW` subprocess execution for optional `ffprobe` / `ffmpeg` stream enrichment, and single-unit Windows RC embedding of the 7-size `MediaStrike-geometric.ico` icon (`ID 1` + `ID 32512`). |
| `ui/core/` | Isomorphic TypeScript playback, queue, A–B loop, subtitle parser, shortcut focus guard (`playerCore.ts`), and Tauri 2 / browser fallback runtime bridge (`bridge.ts`). |
| `ui/components/` & `ui/styles/` | React 19 Dark-Studio workspace (`LeftStudioPanel`, `ScreeningStage`, `QueuePanel`, `TransportDeck`, `ScrubTimeline`, `StudioModals`, `Icons`) styled with WCAG AA-verified studio tokens (`tokens.css`, `studio.css`). |
| `tests/` | Deterministic Node TypeScript unit test suite (`tests/player-core.test.ts`) verifying queue invariants, subtitle parsing & sync offsets, playback rates, A–B loop wrapping, shortcut suppression, WCAG AA theme contrast, and `strike-app.json` metadata contracts. |
| `tools/` & `assets/branding/` | Original clean-room geometric vector identity (`MediaStrike-geometric.svg`, `.png`, 7-size `.ico`), PWDS publisher marks, and `verify_geometric_identity.py` PE icon resource verifier. |

---

## 2. 2026 PWDS Dark-Studio UI Modernization

MediaStrike implements the unified **PWDS Strike 2026 Dark-Studio** visual system (`ui_theme: "pwds-dark-studio"`):

- **Surface & Contrast Hierarchy (`ui/styles/tokens.css`):**
  - Optical screening stage void `#090b0f` (`--ms-stage-void`), primary studio base `#111318` (`--ms-bg-base`), structured header/transport/card panels `#181b22` (`--ms-bg-panel`), elevated controls `#20242e` (`--ms-bg-elevated`), and crisp borders `#252a36` / `#353c4d`.
  - Official **Strike Orange** primary accent `#f97316` (`--ms-accent`, `#fb923c` hover) paired with high-contrast dark studio ink `#090b0f` (`--ms-on-accent`, `7.0:1` contrast) and MediaStrike geometric cyan `#38c3e0` (`--ms-cyan`) for stream telemetry indicators and A–B loop spans.
  - Accessible text hierarchy (`#f4f6fa` primary, `#9da6b8` secondary, `#848ea3` muted — all `>= 4.5:1` WCAG AA across `#111318` and `#181b22`) with `tabular-nums` monospace timecodes and reduced-motion support (`prefers-reduced-motion: reduce`).
- **Resizable 3-Pane Screening Workspace:**
  - Drag-resizable left **Browser / Stream Inspector** drawer (`220px–440px`, `Ctrl+B` / `Ctrl+I`) with instant folder filtering, `A–Z` / `Z–A` sort toggle, recent files list, codec/resolution/FPS telemetry card, caption sync offset controls (`±0.1s`), and A–B loop / timecode bookmark manager.
  - Center **Screening Stage** supporting drag-and-drop media & caption loading, cinema-styled frosted subtitle overlay, animated 24-band audio spectrum stage for audio-only formats, non-destructive error banners, and distraction-free **Focus theater view** (`F11` / double-click).
  - Drag-resizable right **Session Queue** drawer (`230px–440px`, `Ctrl+Q`) supporting up to 1,000 tracks, live filename filtering (`Esc` clears without triggering player hotkeys), up/down reordering, and single-click removal.
- **Precision Scrubbing & Transport Deck:**
  - Full-width pointer-captured `ScrubTimeline` with buffered range bar, hover timecode tooltip, cyan **A–B loop** region (`[` / `]` / `\`), diamond **timecode bookmarks** (`B`), `±5s` seek (`←`/`→` or `J`/`L`), single-frame step (`.`), playback speed presets (`0.5×`–`2.0×`), repeat mode cycling (`Off` / `All` / `One`), volume slider + mute (`M`), and keyboard shortcut reference modal (`?`).

---

## 3. Local Development & Verification

### Prerequisites

- **Node.js:** `22+` (or `24` LTS) with `npm`
- **Rust:** Stable toolchain (`1.85+`, `edition = "2024"`, `x86_64-pc-windows-msvc` on Windows 10/11 with Windows 10/11 SDK `rc.exe`)
- **Optional runtime tools:** `ffmpeg` and `ffprobe` on `PATH` (or via `MEDIASTRIKE_FFMPEG_DIR`) for extended container/codec telemetry and embedded MKV/MP4 subtitle track extraction

### Commands

```powershell
# Install dependencies
npm install

# Run TypeScript unit, contrast, and metadata tests
npm test

# Type-check and build the production React 19 + Vite frontend into dist/
npm run build

# Validate Rust workspace metadata and run pure-Rust core unit tests
cargo metadata --no-deps --format-version 1
cargo test --locked -p mediastrike-core

# Launch interactive Tauri 2 desktop development mode
npx tauri dev

# Build a release Windows x64 executable (with embedded frontend and 7-size geometric icon)
npx tauri build --no-bundle --target x86_64-pc-windows-msvc -- --locked
```

Supported CLI arguments on `MediaStrike.exe` (and the `playstrike.exe` Cargo target):

```powershell
MediaStrike.exe clip-01.mp4 clip-02.mkv
MediaStrike.exe match-vod.mp4 --subtitle commentary.srt
MediaStrike.exe match-vod.mp4 --focus-view
```

---

## 4. Windows Release Workflow & Launcher Integration

[`strike-app.json`](strike-app.json) defines canonical metadata for **PWDS Strike Launcher** discovery:

- **App ID / Bundle ID:** `mediastrike` / `com.pwds.mediastrike`
- **Lane / Theme:** `bucket_b` / `pwds-dark-studio`
- **Primary Executable:** `MediaStrike.exe`
- **Portable Archive:** `MediaStrike-windows-x64.zip`
- **Session State Directory:** `%APPDATA%\MediaStrike` (`session.json`, overridable via `MEDIASTRIKE_CONFIG_DIR`)

[`.github/workflows/release-windows.yml`](.github/workflows/release-windows.yml) builds and packages official Windows x64 releases on `windows-latest` via `workflow_dispatch` and `v*` tags:

1. Runs `npm ci`, `npm test`, `npm run build`, `cargo test --locked -p mediastrike-core`, and `python tools/test_icon_resource_verifier.py`.
2. Builds the locked `x86_64-pc-windows-msvc` Tauri 2 release executable (`npx tauri build --no-bundle --target x86_64-pc-windows-msvc -- --locked`) with the compiled `dist/` frontend embedded via `tauri/custom-protocol`.
3. Stages `MediaStrike.exe`, verifies its `x86_64` Windows GUI PE header (`Machine 0x8664`, `Subsystem 2`), and validates the embedded 7-size (`16`–`256` px) geometric icon table via `tools/verify_geometric_identity.py`.
4. Packages `MediaStrike-windows-x64.zip` (containing `MediaStrike.exe`, `strike-app.json`, `build-manifest.json`, `LICENSE`, `ATTRIBUTION.md`, `PROJECT.md`, and `README.md` at the archive root), emits `build-manifest.json` (SHA-256 digests, version, commit, binary metadata) and `SHA256SUMS.txt`, uploads the `MediaStrike-windows-x64` workflow artifact, and publishes a GitHub Release on `v*` tags.
