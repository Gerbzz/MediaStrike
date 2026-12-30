# MediaStrike's VLC-parity work

The product goal is VLC-class desktop media capability in a Rust application with a player layout informed by [Juxtopposed's VLC redesign video](https://www.youtube.com/watch?v=ERFeOgqk324) and its linked [Figma community file](https://www.figma.com/community/file/1691465999134370980). The video shows a near-black playback canvas, restrained orange accents, a compact transport rail, a left library rail, and an optional playlist panel (notably around 9:30 and 13:30). MediaStrike implements its own layout and keeps the approved PWDS lyrebird artwork. The Figma canvas and reuse terms have not been verified; no design assets are copied.

## Current Tauri player

The [studio](JUXTOPPOSED_LAYOUT_REFERENCE.md) plays local files and HTTP(S) sources in the WebView. HLS playlists use native playback where available and hls.js elsewhere. Supported codecs depend on the runtime. Cross-origin media may require server permission for Web Audio, frame previews and PNG snapshots.

The desktop bridge links the `vlc-rust` prelude. About and Inspector show a FourCC sample and the build-time count of ported Rust source files. That count measures source coverage. It does not indicate how many codecs or modules the player can run.

The [browser tests](../tests/e2e-smoke.mjs) cover the library, resume positions, playlist, playback controls, focus view, EQ, video effects, snapshots, streaming and subtitle styling and timing. Embedded text tracks on desktop require ffprobe and ffmpeg. Conversion, disc playback and output streaming remain open.

## Historical GStreamer preview

The following comparison records the earlier player against VideoLAN's [desktop basic usage](https://docs.videolan.me/vlc-user/desktop/3.0/en/basic/index.html) and [advanced usage](https://docs.videolan.me/vlc-user/desktop/3.0/en/advanced/index.html).

| Area | Earlier MediaStrike implementation | Verification and remaining work at that time |
| --- | --- | --- |
| Local playback | Open local video/audio by picker, drop, or launch path; play/pause, seek, volume, and 0.5×/1×/1.5×/2× speed presets; session queue with next/previous and repeat | Synthetic AVI decoded on hosted Windows and appeared in a native renderer capture. The capture shows two files in the queue, and queue behavior has unit tests. Hosted synthetic-media checks cover speed through seek, queue, subtitle replacement, focus, and repeat. Multi-file UI interaction and audible output still need hands-on review. |
| Playlist and library | Rust-managed session queue, selection, and optional right panel | Two queued test files are visible in the native capture. No saved playlists, media scanning, sort, reorder, metadata index, or persistent library yet; queue filtering exists but has not had an interactive review. |
| Video presentation | Decoded frames copied to an egui texture, bounded to 4096 x 2160; F11 or a button opens a video-focused window view with a compact transport row | [Source-matched native renderer captures](FOCUS_VIEW_FINAL_CAPTURE_PROVENANCE.md) show the normal and focused layouts. Native F11/button clicks and actual display fullscreen remain unverified. No snapshot command, aspect/crop, deinterlace, HDR, 360-degree display, or measured large-video performance. |
| Audio | GStreamer audio sink, volume slider, and mute control in both player views; mute persists across queue and subtitle pipeline changes | Hosted generated-media test covers pipeline mute state and continuity. No track/output selection, equalizer, visualization, effects, or verified audible playback. |
| Subtitles | playbin3 text-stream discovery and selection; Subtitles menu with Off/track choices and local `.srt`/`.vtt` file picker or launch option | Hosted Windows tests exercised two embedded tracks, Off, simulated file choices while playing and paused, malformed-file recovery, Repeat one, and newer choices during a pending load. [Source-bound native captures](SUBTITLE_FINAL_CAPTURE_PROVENANCE.md) visibly rendered synthetic SRT and WebVTT captions from the verified follow-up app source. Actual menu and picker clicks, styling, offset/synchronization, and format breadth remain unverified. |
| Navigation | File queue and time seek | Bookmarks, chapters, titles, programs, and recent media remain. |
| Sources | Local files only | Network streams, discs, capture devices, and optical media remain. |
| Creation and streaming | None | Recording, conversion/transcoding, stream output, and remote control remain. |
| Extensibility and settings | About view only | Preferences, keyboard customization, plugins/extensions, profiles, and accessibility review remain. |
| Distribution | Source and hosted preview build | No licensed runtime bundle, installer, clean-machine test, or release artifact. |

The application and queue/UI logic are written in Rust. Decoding and media pipeline behavior currently come from the native GStreamer runtime and installed plugins; MediaStrike is not a pure-Rust codec implementation. VLC's scope also includes codecs and protocols beyond the installed GStreamer setup. Codec, plugin, and design-asset licenses must be checked before any distribution or reuse.
