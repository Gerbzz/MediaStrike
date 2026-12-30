<p align="center">
  <a href="https://gerbzz.github.io/MediaStrike/"><strong>MediaStrike website</strong></a>
  &nbsp; · &nbsp; <a href="https://github.com/Gerbzz/MediaStrike/releases/latest">Windows download</a>
  &nbsp; · &nbsp; <a href="https://gerbzz.github.io/MediaStrike/#ch-timeline">Gallery</a>
</p>

<p align="center">
  <img src="assets/branding/MediaStrike-geometric.png" alt="MediaStrike v2 instant-recognition logo" width="128" height="128" />
</p>

<h1 align="center">MediaStrike</h1>

<p align="center">
  <strong>Press play on media you already have. A dark-studio Windows desktop player and local clip screening deck for video and audio files.</strong>
</p>

<p align="center">
  Tauri 2 + React 19 + Rust &nbsp; · &nbsp; Windows x64 &nbsp; · &nbsp; <a href="LICENSE">MIT license</a> &nbsp; · &nbsp; <a href="https://github.com/Gerbzz/MediaStrike/actions/workflows/release-windows.yml">Windows builds</a> &nbsp; · &nbsp; <a href="ATTRIBUTION.md">Attribution</a>
</p>

<p align="center">
  <a href="https://gerbzz.github.io/MediaStrike/"><img src="docs/assets/mediastrike-workspace.png" width="100%" alt="MediaStrike playing The Last Lookout with a thumbnail playlist and timeline in dark mode" /></a>
</p>

## Screen local clips cleanly

<p align="center">
  <img src="docs/assets/mediastrike-overview.svg" alt="Play and scrub with precision, bracket A–B loops, and sync SRT or VTT captions." width="100%" />
</p>

1. Download the [latest Windows ZIP](https://github.com/Gerbzz/MediaStrike/releases/latest) (`MediaStrike-windows-x64.zip`), extract it, and launch `MediaStrike.exe`.
2. Open files (`Ctrl+O`), drop video or audio clips directly onto the stage, browse the media library (`Ctrl+B`), or open an HTTP(S) media URL (`Ctrl+N`).
3. Hover over the timeline to preview a frame, save the current frame as a PNG (`Shift+S`), set **A–B loop** brackets (<kbd>[</kbd> / <kbd>]</kbd> / <kbd>\</kbd>), drop **timecode bookmarks** (<kbd>B</kbd>), step single frames (<kbd>.</kbd>), or press <kbd>F11</kbd> for distraction-free **Focus view**.
4. Drop external `.srt` / `.vtt` files onto the stage or extract embedded MKV/MP4 subtitle tracks when `ffmpeg` is available, and use the Subtitles drawer to adjust sync in 50 ms steps.
5. Open the command menu (`Ctrl+K`) for settings, recent files and studio tools. The effects drawer includes a ten-band equalizer, video filters and aspect controls.

> Launch directly from PowerShell or Windows Explorer with arguments:
> ```powershell
> MediaStrike.exe path\to\first.mp4 path\to\second.mp4
> MediaStrike.exe path\to\clip.mp4 --subtitle path\to\captions.srt
> MediaStrike.exe path\to\clip.mp4 --focus-view
> ```

## Studio views

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/screenshots/mediastrike-library-dark.png"><img src="assets/screenshots/mediastrike-library-dark.png" width="100%" alt="Media library showing five resumable films and a folder of thumbnails" /></a>
      <br/><strong>Media library (<kbd>Ctrl+B</kbd>)</strong><br/>
      Resume a film from Continue Watching or sort the folder by name, type, size or duration.
    </td>
    <td width="50%" valign="top">
      <a href="assets/screenshots/mediastrike-focus-dark.png"><img src="assets/screenshots/mediastrike-focus-dark.png" width="100%" alt="Full-window film with floating playback controls" /></a>
      <br/><strong>Focus view (<kbd>F11</kbd>)</strong><br/>
      Double-click a video or press <kbd>F11</kbd> to hide the panels. Press <kbd>Esc</kbd> to restore them.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/screenshots/mediastrike-eq-dark.png"><img src="assets/screenshots/mediastrike-eq-dark.png" width="100%" alt="Ten-band equalizer with the Cinema preset and preamp at minus six decibels" /></a>
      <br/><strong>Studio effects</strong><br/>
      Choose one of six EQ presets, adjust the picture or sync subtitles against a live cue list.
    </td>
    <td width="50%" valign="top">
      <a href="assets/screenshots/mediastrike-player-light.png"><img src="assets/screenshots/mediastrike-player-light.png" width="100%" alt="Light theme with a video playing beside an eight-item playlist" /></a>
      <br/><strong>Light theme</strong><br/>
      Switch themes in Settings or the top bar. The video background stays black in both themes.
    </td>
  </tr>
</table>

[Explore the interactive gallery and project index](https://gerbzz.github.io/MediaStrike/#ch-timeline) · [Project guide](PROJECT.md) · [Verification notes](VERIFY.md)

## Development

<details>
<summary><strong>Workspace guide</strong> · Pure-Rust core, Tauri 2 desktop shell, and React 19 studio frontend</summary>

| Path | What it does |
| --- | --- |
| [`crates/mediastrike-core`](crates/mediastrike-core) | Pure-Rust (`edition = "2024"`) library: 1,000-item `MediaQueue` (`RepeatMode` Off / All / One), bounded `scan_media_folder` (10,000-entry guard), canonical path matching, `.srt`/`.vtt` parser & WebVTT converter, `ffprobe` stream metadata prober, CLI argument parser, and optional `--features gstreamer` `playbin3` backend. |
| [`crates/vlc-rust`](crates/vlc-rust) | The desktop bridge links the Rust prelude for a FourCC sample and counts ported sources at build time. About and Inspector show both values. The full module tree is a default feature of the standalone crate. Playback uses the WebView media element. |
| [`src-tauri`](src-tauri) | Tauri 2 native Windows host (`com.pwds.mediastrike`): 15 IPC commands, `asset://` local streaming, WebView2 playback, atomic `%APPDATA%\MediaStrike\session.json` persistence, and embedded 7-size `MediaStrike-geometric.ico`. |
| [`ui`](ui) | React 19 + TypeScript 5.9 dark-studio frontend (`LeftStudioPanel`, `ScreeningStage`, `QueuePanel`, `TransportDeck`, `ScrubTimeline`, `StudioModals`) plus isomorphic `ui/core/playerCore.ts` & `bridge.ts`. |
| [`tests`](tests) | Node TypeScript unit tests (`tests/player-core.test.ts`) covering queue invariants, subtitle parsing & sync offsets, A–B loop wrapping, shortcut suppression, WCAG AA contrast, and `strike-app.json` metadata contracts. |
| [`tools`](tools) & [`assets/branding`](assets/branding) | Original clean-room Strike geometric vector identity (`assets/branding/MediaStrike-geometric.svg`), PWDS publisher marks, and `verify_geometric_identity.py` PE icon resource verifier. |

</details>

<details>
<summary><strong>Build and verify on Windows</strong></summary>

Prerequisites: **Node.js 22+** and **Rust 1.85+ (edition 2024)** on Windows 10/11. Optional `ffmpeg` / `ffprobe` on `PATH` (or `MEDIASTRIKE_FFMPEG_DIR`) enriches stream telemetry and embedded MKV/MP4 subtitle extraction.

```powershell
# Install dependencies, run TS tests, and build frontend
npm.cmd install
npm.cmd test
npm.cmd run build
# Requires FFmpeg and Chromium, Chrome or Edge
npm.cmd run test:e2e
node tools/capture-screenshots.mjs

# Run pure-Rust core tests
cargo test --locked -p mediastrike-core

# Launch Tauri 2 desktop development shell
npx.cmd tauri dev

# Build release Windows x64 executable (with embedded frontend & 7-size geometric icon)
npx.cmd tauri build --no-bundle --target x86_64-pc-windows-msvc -- --locked
```

To verify a downloaded release archive against `SHA256SUMS.txt` from [GitHub Releases](https://github.com/Gerbzz/MediaStrike/releases):

```powershell
Get-FileHash .\MediaStrike-windows-x64.zip -Algorithm SHA256
```

</details>

## Publisher, brand artwork & licensing

<p align="center">
  <a href="https://prowebdevsolutions.com"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/PWDS-logo-orange.svg">
    <img src="assets/branding/PWDS-logo.png" alt="PWDS company logo" width="120">
  </picture></a>
</p>
<p align="center"><strong>Published by PWDS (ProWebDevSolutions)</strong></p>

- **License:** First-party source is published by **PWDS (ProWebDevSolutions)** under the [MIT License](LICENSE). See [ATTRIBUTION.md](ATTRIBUTION.md) for full open-source dependency and provenance notices.
- **Brand artwork:** The company mark above is the [official PWDS logo](https://github.com/Gerbzz/PWDS-Website/blob/main/public/prowebdevsolutions-logo.png) with the [official orange display asset](https://prowebdevsolutions.com/images/prowebdevsolutions-logo-orange.svg) for dark backgrounds. The playback mark (`assets/branding/MediaStrike-geometric.svg`) is original PWDS Strike suite artwork; historical provenance artwork (`assets/branding/playstrike-lyrebird-icon.png`) remains preserved unmodified.
- **Release packaging:** Official Windows x64 releases are built on GitHub-hosted runners via [`.github/workflows/release-windows.yml`](.github/workflows/release-windows.yml) with verified PE geometric icons, `build-manifest.json`, `SHA256SUMS.txt`, and Azure Artifact Signing support.
