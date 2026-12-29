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
  <a href="https://gerbzz.github.io/MediaStrike/"><img src="docs/assets/mediastrike-workspace.png" width="100%" alt="MediaStrike 3-pane dark-studio workspace playing a 1080p clip with SRT captions, A–B loop range, and session queue" /></a>
</p>

## Screen local clips cleanly

<p align="center">
  <img src="docs/assets/mediastrike-overview.svg" alt="Play and scrub with precision, bracket A–B loops, and sync SRT or VTT captions." width="100%" />
</p>

1. Download the [latest Windows ZIP](https://github.com/Gerbzz/MediaStrike/releases/latest) (`MediaStrike-windows-x64.zip`), extract it, and launch `MediaStrike.exe`.
2. Open files (`Ctrl+O`), drop video or audio clips directly onto the stage, or browse a local folder (`Ctrl+B`) sorted `A–Z` or `Z–A`.
3. Scrub with hover timecode preview, set **A–B loop** brackets (<kbd>[</kbd> / <kbd>]</kbd> / <kbd>\</kbd>), drop **timecode bookmarks** (<kbd>B</kbd>), step single frames (<kbd>.</kbd>), or press <kbd>F11</kbd> for distraction-free **Focus view**.
4. Drop external `.srt` / `.vtt` files onto the stage or extract embedded MKV/MP4 subtitle tracks when `ffmpeg` is available, with real-time `±0.1s` sync offset controls.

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
      <a href="docs/assets/mediastrike-inspector.png"><img src="docs/assets/mediastrike-inspector.png" width="100%" alt="MediaStrike Stream Inspector panel showing telemetry, caption sync offset, A–B loop bookmarks, and subtitle menu" /></a>
      <br/><strong>Stream Inspector &amp; caption sync</strong><br/>
      Inspect resolution, codec, and duration while adjusting <code>.srt</code> / <code>.vtt</code> sync offset (<code>±0.1s</code>), A–B loops, and bookmarks (<kbd>Ctrl+I</kbd>).
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/mediastrike-focus-view.png"><img src="docs/assets/mediastrike-focus-view.png" width="100%" alt="MediaStrike Focus theater view hiding side rails for full-width captioned playback" /></a>
      <br/><strong>Focus theater view (<kbd>F11</kbd>)</strong><br/>
      Collapse both side drawers with <kbd>F11</kbd> or double-click for edge-to-edge playback with video-anchored captions and a compact transport bar.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/assets/mediastrike-audio-stage.png"><img src="docs/assets/mediastrike-audio-stage.png" width="100%" alt="MediaStrike audio screening stage with live 24-band audio spectrum and session queue" /></a>
      <br/><strong>Audio screening stage</strong><br/>
      Play <code>FLAC</code>, <code>WAV</code>, <code>MP3</code>, <code>M4A</code>, <code>AAC</code>, <code>OGG</code>, and <code>OPUS</code> tracks with a real Web Audio 24-band FFT spectrum display inside your mixed session queue.
    </td>
    <td width="50%" valign="top">
      <a href="docs/assets/mediastrike-shortcuts.png"><img src="docs/assets/mediastrike-shortcuts.png" width="100%" alt="MediaStrike Keyboard Shortcuts modal showing grouped studio hotkeys" /></a>
      <br/><strong>Keyboard-first controls (<kbd>?</kbd>)</strong><br/>
      Full <kbd>J</kbd>/<kbd>K</kbd>/<kbd>L</kbd> transport, single-frame advance (<kbd>.</kbd>), speed presets (<code>0.5×</code>–<code>2.0×</code>), and automatic hotkey suppression while filtering.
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
| [`src-tauri`](src-tauri) | Tauri 2 native Windows host (`com.pwds.mediastrike`): 14 typed IPC commands, zero-copy `asset://` local streaming, hardware WebView2 D3D11VA/NVDEC decoding, atomic `%APPDATA%\MediaStrike\session.json` persistence, and embedded 7-size `MediaStrike-geometric.ico`. |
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
