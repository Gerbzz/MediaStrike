# MediaStrike Verification Guide

MediaStrike ships with deterministic unit, Rust core, Playwright end-to-end smoke, and PE icon verification suites.

## 1. Automated Verification Commands (Windows PowerShell)

```powershell
# TypeScript pure-core, subtitle parser, queue, and WCAG AA token contrast tests
npm.cmd test

# Production typecheck + Vite bundle (self-hosted WOFF2 typography + assets)
npm.cmd run build

# Real headless Chromium E2E smoke test suite (8 end-to-end workflows, synthetic MP4/WAV/SRT/VTT)
npm.cmd run test:e2e

# Pure-Rust core tests (queue, scanner, subtitle parser, ffprobe parser, CLI args)
$env:CARGO_BUILD_JOBS = '2'
cargo test --locked -p mediastrike-core

# Tauri 2 desktop binary build + PE icon resource verification
cargo build --locked --release -p mediastrike --bin playstrike
```

## 2. Automated E2E Smoke Coverage (`tests/e2e-smoke.mjs`)

1. **Cold launch & responsive layout**: verifies auto-collapsed empty drawers, honest supported format badges (no AVI), zero console/page errors, `880×560` minimum viewport clamping (`main.ms-stage >= 360px` with zero horizontal overflow), and keyboard-accessible splitter resizing.
2. **Video & real Web Audio FFT spectrum**: decodes synthetic H.264/AAC MP4, checks dynamic window title, verifies honest Inspector telemetry (real file size, resolution, zero fabricated GPU decode fallback), timecode/remaining toggle, and verifies the live 24-band Web Audio `AnalyserNode` spectrum produces non-zero energy on audible WAV, `0` on pause, and `0` on digital silence.
3. **Drag-and-drop round-trip**: verifies browser `DataTransfer` drops for media and `.srt` files plus unsupported-file error recovery without interrupting active playback.
4. **Session queue lifecycle & subtitle isolation**: multi-file enqueue, queue filter/clear, reorder, remove, `Repeat off / all / one` end-of-stream transitions, strict track-switch subtitle & offset isolation, disabled popover sync guards when no caption track is active, and inline Clear Queue confirmation.
5. **Subtitle lifecycle**: `.srt` and `.vtt` loading, live cue rendering anchored inside the rendered video picture box, `±0.1s` sync offset parity between Inspector and Captions popover, `C` toggle, and malformed subtitle recovery.
6. **Review tooling**: A–B loop bracket wrap (`[` / `]` / `\`), clickable timeline bookmark diamonds (`B`), forward/backward single-frame step (`.` / `,`), and monotonic studio speed cycling (`S`).
7. **Keyboard accessibility & modal isolation**: `ScrubTimeline` single `±5s` seek (no double-seek), ARIA menu `ArrowDown`/`Escape` with trigger focus return, native `<dialog>` Shortcuts & About modal isolation (global shortcuts blocked while open), and search-input shortcut suppression.
8. **Focus view & session persistence**: `F11`, Focus toggle button, and `Escape` transitions plus `localStorage` session persistence across reload.

## 3. Refreshing Live Screenshots

```powershell
npm.cmd run build
node tools/capture-screenshots.mjs
```

Captures live decoded renders into `docs/screenshots/` and updates the gallery assets in `docs/assets/`.
