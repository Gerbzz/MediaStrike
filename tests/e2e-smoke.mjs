/**
 * MediaStrike Automated End-to-End Smoke Test Suite
 *
 * Exercises real Vite production bundle in headless Chromium via playwright-core
 * against freshly generated synthetic MP4, WAV (signal + silence), SRT, and VTT fixtures:
 *   1. Cold launch empty state, honest format badges (no AVI), min-viewport 880x560 layout clamp, keyboard splitters
 *   2. Video + audio playback, timecode/remaining toggle, honest Inspector telemetry (no fabricated GPU lie, real file size),
 *      and REAL Web Audio API AnalyserNode 24-band FFT spectrum (signal > 0, paused = 0, silence = 0)
 *   3. Drag-and-drop round-trip for media + .srt + unsupported file error recovery
 *   4. Session queue lifecycle: multi-file add, filter/clear, select, reorder, remove, repeat off/all/one,
 *      track-switch subtitle isolation, and confirmed clear-queue reset
 *   5. Subtitles lifecycle: .srt & .vtt cue rendering anchored inside video frame, ±0.1s sync offset parity
 *      between Inspector & Captions popover, C toggle, malformed file recovery
 *   6. Review tooling: A-B loop wrap, mouse + keyboard + clickable timeline diamond bookmarks, +/-1 frame step,
 *      monotonic studio speed cycling (0.5x..2.0x)
 *   7. Keyboard accessibility & modal isolation: ScrubTimeline single ±5s seek (no double-seek), ARIA menu
 *      Arrow/Escape/focus-return, native <dialog> Shortcuts & About modal isolation, input shortcut suppression
 *   8–15. Focus, virtualized queue, library resume, real EQ, filters, snapshots, streams, themes and fallback
 */

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const DIST_DIR = path.join(REPO_ROOT, 'dist');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.mp4': 'video/mp4',
  '.webm': 'video/webm',
  '.mp3': 'audio/mpeg',
  '.m3u8': 'application/vnd.apple.mpegurl',
  '.ts': 'video/mp2t',
  '.wav': 'audio/wav',
  '.srt': 'text/plain; charset=utf-8',
  '.vtt': 'text/vtt; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
};

function resolveBrowserExecutable() {
  const candidates = [];
  try {
    const pwDefault = chromium.executablePath();
    if (pwDefault) candidates.push(pwDefault);
  } catch {
    // Ignore
  }

  const localAppData = process.env.LOCALAPPDATA;
  if (localAppData) {
    const pwDir = path.join(localAppData, 'ms-playwright');
    if (fs.existsSync(pwDir)) {
      const dirs = fs
        .readdirSync(pwDir)
        .filter((d) => d.startsWith('chromium-'))
        .sort()
        .reverse();
      for (const dir of dirs) {
        candidates.push(path.join(pwDir, dir, 'chrome-win64', 'chrome.exe'));
        candidates.push(path.join(pwDir, dir, 'chrome-win', 'chrome.exe'));
      }
    }
  }

  candidates.push(
    'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  );

  for (const exe of candidates) {
    if (exe && fs.existsSync(exe)) return exe;
  }
  throw new Error(
    `No Chromium/Chrome/Edge executable found. Checked:\n${candidates.join('\n')}`,
  );
}

/** Synthesize a real PCM 16-bit stereo WAV buffer in pure Node.js */
function buildWavBuffer({ durationSecs, sampleRate = 48000, freqs = [], amplitude = 0.45 }) {
  const numChannels = 2;
  const bitsPerSample = 16;
  const numSamples = Math.floor(durationSecs * sampleRate);
  const blockAlign = (numChannels * bitsPerSample) / 8;
  const byteRate = sampleRate * blockAlign;
  const dataSize = numSamples * blockAlign;
  const buf = Buffer.alloc(44 + dataSize);

  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20); // PCM
  buf.writeUInt16LE(numChannels, 22);
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(byteRate, 28);
  buf.writeUInt16LE(blockAlign, 32);
  buf.writeUInt16LE(bitsPerSample, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);

  if (freqs.length > 0 && amplitude > 0) {
    const scale = amplitude / freqs.length;
    for (let i = 0; i < numSamples; i++) {
      const t = i / sampleRate;
      let sample = 0;
      for (const f of freqs) {
        sample += Math.sin(2 * Math.PI * f * t) * scale;
      }
      const int16 = Math.max(-32767, Math.min(32767, Math.round(sample * 32767)));
      const offset = 44 + i * blockAlign;
      buf.writeInt16LE(int16, offset);
      buf.writeInt16LE(int16, offset + 2);
    }
  }
  return buf;
}

function generateFixtures(fixtureDir) {
  fs.mkdirSync(fixtureDir, { recursive: true });

  const alphaMp4 = path.join(fixtureDir, 'studio-reel-1080p.mp4');
  const betaMp4 = path.join(fixtureDir, 'interview-cut-02.mp4');
  const toneWav = path.join(fixtureDir, 'master-mix-24bit.wav');
  const silenceWav = path.join(fixtureDir, 'digital-silence.wav');
  const validSrt = path.join(fixtureDir, 'screening-notes.srt');
  const validVtt = path.join(fixtureDir, 'alt-captions.vtt');
  const brokenSrt = path.join(fixtureDir, 'broken-captions.srt');
  const unsupportedTxt = path.join(fixtureDir, 'readme-notes.txt');

  // Generate 12s 1280x720 MP4 (clip alpha) and 4s 1280x720 MP4 (clip beta) via ffmpeg
  execFileSync(
    'ffmpeg',
    [
      '-y',
      '-v', 'error',
      '-f', 'lavfi', '-i', 'testsrc2=size=1280x720:rate=24:duration=12',
      '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=12',
      '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p',
      '-c:a', 'aac', '-b:a', '96k',
      '-movflags', '+faststart',
      alphaMp4,
    ],
    { stdio: 'pipe' },
  );

  execFileSync(
    'ffmpeg',
    [
      '-y',
      '-v', 'error',
      '-f', 'lavfi', '-i', 'smptebars=size=1280x720:rate=24:duration=4',
      '-f', 'lavfi', '-i', 'sine=frequency=660:sample_rate=48000:duration=4',
      '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p',
      '-c:a', 'aac', '-b:a', '96k',
      '-movflags', '+faststart',
      betaMp4,
    ],
    { stdio: 'pipe' },
  );

  execFileSync('ffmpeg', ['-y', '-v', 'error', '-i', betaMp4, '-c', 'copy', '-f', 'hls',
    '-hls_time', '2', '-hls_playlist_type', 'vod', path.join(fixtureDir, 'stream.m3u8')]);

  fs.writeFileSync(
    toneWav,
    buildWavBuffer({ durationSecs: 5, freqs: [220, 440, 880, 1760, 3520], amplitude: 0.65 }),
  );
  fs.writeFileSync(
    silenceWav,
    buildWavBuffer({ durationSecs: 3, freqs: [], amplitude: 0 }),
  );

  fs.writeFileSync(
    validSrt,
    [
      '1',
      '00:00:00,500 --> 00:00:02,500',
      'Color grade pass 02 — optical screening locked at 24 fps.',
      '',
      '2',
      '00:00:03,000 --> 00:00:11,500',
      'Cue two verified across precision scrub timeline.',
      '',
    ].join('\r\n'),
    'utf8',
  );

  fs.writeFileSync(
    validVtt,
    [
      'WEBVTT',
      '',
      '1',
      '00:00:00.200 --> 00:00:11.000',
      'WebVTT secondary caption track active.',
      '',
    ].join('\n'),
    'utf8',
  );

  fs.writeFileSync(brokenSrt, 'this is not a valid subtitle file at all\n', 'utf8');
  fs.writeFileSync(unsupportedTxt, 'unsupported plain text file\n', 'utf8');

  return { alphaMp4, betaMp4, toneWav, silenceWav, validSrt, validVtt, brokenSrt, unsupportedTxt };
}

/** Static + HTTP Range-capable server serving `dist/` and `/fixtures/*` */
function startServer(distDir, fixtureDir) {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      let filePath;
      if (reqUrl.pathname.startsWith('/fixtures/')) {
        const rel = decodeURIComponent(reqUrl.pathname.slice('/fixtures/'.length));
        filePath = path.join(fixtureDir, path.basename(rel));
      } else {
        const rel = reqUrl.pathname === '/' ? 'index.html' : reqUrl.pathname.replace(/^\/+/, '');
        filePath = path.join(distDir, rel);
      }

      if (!fs.existsSync(filePath) || !fs.statSync(filePath).isFile()) {
        res.writeHead(404);
        res.end('Not found');
        return;
      }

      const stat = fs.statSync(filePath);
      const ext = path.extname(filePath).toLowerCase();
      const contentType = MIME_TYPES[ext] || 'application/octet-stream';

      if (req.method === 'HEAD') {
        res.writeHead(200, {
          'Content-Type': contentType,
          'Content-Length': stat.size,
          'Accept-Ranges': 'bytes',
        });
        res.end();
        return;
      }

      const range = req.headers.range;
      if (range) {
        const match = range.match(/bytes=(\d+)-(\d*)/);
        if (match) {
          const start = Number(match[1]);
          const end = match[2] ? Math.min(stat.size - 1, Number(match[2])) : stat.size - 1;
          res.writeHead(206, {
            'Content-Range': `bytes ${start}-${end}/${stat.size}`,
            'Accept-Ranges': 'bytes',
            'Content-Length': end - start + 1,
            'Content-Type': contentType,
          });
          fs.createReadStream(filePath, { start, end }).pipe(res);
          return;
        }
      }

      res.writeHead(200, {
        'Content-Type': contentType,
        'Content-Length': stat.size,
        'Accept-Ranges': 'bytes',
      });
      fs.createReadStream(filePath).pipe(res);
    });

    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolve({ server, baseUrl: `http://127.0.0.1:${addr.port}` });
    });
  });
}

function startCorsAssetServer(fixtureDir) {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      const filePath = path.join(fixtureDir, path.basename(decodeURIComponent(reqUrl.pathname)));
      if (!fs.existsSync(filePath) || !fs.statSync(filePath).isFile()) {
        res.writeHead(404, { 'Access-Control-Allow-Origin': '*' });
        res.end('Not found');
        return;
      }
      const stat = fs.statSync(filePath);
      const ext = path.extname(filePath).toLowerCase();
      const ct = MIME_TYPES[ext] || 'application/octet-stream';
      const headers = {
        'Content-Type': ct,
        'Content-Length': stat.size,
        'Accept-Ranges': 'bytes',
        'Access-Control-Allow-Origin': '*',
      };
      if (req.method === 'HEAD') {
        res.writeHead(200, headers);
        res.end();
        return;
      }
      res.writeHead(200, headers);
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => {
      resolve({ server, corsBaseUrl: `http://127.0.0.1:${server.address().port}` });
    });
  });
}

async function runTests() {
  if (!fs.existsSync(path.join(DIST_DIR, 'index.html'))) {
    throw new Error('dist/index.html missing — run `npm run build` before `npm run test:e2e`.');
  }

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mediastrike-e2e-'));
  const fixtures = generateFixtures(tmpDir);
  const { server, baseUrl } = await startServer(DIST_DIR, tmpDir);
  const { server: corsServer, corsBaseUrl } = await startCorsAssetServer(tmpDir);
  const executablePath = resolveBrowserExecutable();

  let browser;
  const results = [];

  async function step(name, fn) {
    const t0 = Date.now();
    await fn();
    const dt = Date.now() - t0;
    results.push({ name, ms: dt });
    console.log(`  PASS  ${name} (${dt}ms)`);
  }

  try {
    browser = await chromium.launch({
      executablePath,
      headless: true,
      args: [
        '--autoplay-policy=no-user-gesture-required',
        '--use-fake-ui-for-media-stream',
        '--mute-audio',
      ],
    });

    const context = await browser.newContext({ viewport: { width: 1340, height: 820 } });
    const page = await context.newPage();

    page.setDefaultTimeout(8000);
    const button = (name) => page.getByRole('button', { name, exact: true });
    const checkLayout = async () => {
      const issues = await page.evaluate(() => {
        const nodes = document.querySelectorAll('html, body, .ms-app, .ms-transport-row, .ms-rail, .ms-topbar, .ms-workspace, .ms-side-panel, .ms-effects-body, .ms-library, .ms-panel-scroll');
        return Array.from(nodes).filter((node) => node.scrollWidth > node.clientWidth + 1 ||
          node.getBoundingClientRect().right > innerWidth + 1 || node.getBoundingClientRect().bottom > innerHeight + 1)
          .map((node) => [node.className || node.tagName, node.scrollWidth, node.clientWidth]);
      });
      assert.deepEqual(issues, [], 'No overflowing workspace or controls');
      assert.equal(await page.locator('vite-error-overlay').count(), 0);
    };

    const consoleErrors = [];
    const corsWarnings = [];
    const pageErrors = [];
    page.on('console', (msg) => {
      if (['error', 'warning'].includes(msg.type())) consoleErrors.push(msg.text());
      if (/outputs zeroes|CORS access restrictions/i.test(msg.text())) {
        corsWarnings.push(msg.text());
      }
    });
    page.on('pageerror', (err) => {
      pageErrors.push(err.message || String(err));
    });

    // -------------------------------------------------------------------------
    // FLOW 1: Cold launch, honest format badges, responsive 880x560 layout clamp & splitters
    // -------------------------------------------------------------------------
    await step('1. Cold launch empty state, honest formats (no AVI), and 880x560 responsive clamp', async () => {
      await page.goto(baseUrl, { waitUntil: 'networkidle' });
      await page.waitForSelector('.ms-empty-card');

      // Cold startup auto-collapses empty drawers (no 7x CTA clutter)
      const sidePanels = await page.locator('.ms-side-panel').count();
      assert.equal(sidePanels, 0, 'Expected empty drawers to start collapsed on clean cold launch');

      // Honest format strip: no AVI badge!
      const badges = await page.locator('.ms-format-strip .ms-badge').allTextContents();
      assert.ok(badges.includes('MP4') && badges.includes('WebM') && badges.includes('WAV'));
      assert.equal(badges.includes('AVI'), false, 'AVI must not be advertised without native demux');

      // Verify zero duplicate Focus button in topbar
      const topbarFocus = await page.locator('.ms-topbar button:has-text("Focus")').count();
      assert.equal(topbarFocus, 0, 'Duplicate topbar Focus button must be removed');

      assert.equal(await page.title(), 'MediaStrike');
      assert.equal(new URL(page.url()).origin, baseUrl);
      assert.equal((await page.locator('.ms-rail').boundingBox()).width, 56);
      assert.equal(await page.locator('.ms-rail button[aria-label][title] svg').count(), 8);
      assert.deepEqual(await page.evaluate(() => ['--ms-bg-base', '--ms-bg-panel', '--ms-accent'].map(
        (name) => getComputedStyle(document.querySelector('.ms-app')).getPropertyValue(name).trim())),
        ['#121212', '#181818', '#f97316']);
      await checkLayout();
      // Check responsive min-viewport 880x560 with BOTH drawers open
      await page.setViewportSize({ width: 880, height: 560 });
      await page.locator('button[aria-label="Media inspector"]').click();
      await page.locator('button[aria-label="Toggle playlist"]').click();
      await page.waitForSelector('aside[aria-label="Session queue"]');
      await checkLayout();

      const stageBox = await page.locator('main.ms-stage').boundingBox();
      assert.ok(stageBox && stageBox.width >= 355, `Expected center stage >= 355px at 880x560, got ${stageBox?.width}`);
      const overflowX = await page.evaluate(
        () => document.documentElement.scrollWidth > window.innerWidth,
      );
      assert.equal(overflowX, false, 'No horizontal overflow allowed at 880x560');

      // Keyboard-accessible splitter test
      await page.setViewportSize({ width: 1340, height: 820 });
      await page.waitForFunction(() => window.innerWidth === 1340);
      await page.waitForTimeout(50);
      const leftPanel = page.locator('aside[aria-label="Stream inspector and marks"]');
      const beforeW = (await leftPanel.boundingBox()).width;
      const leftSplitter = page.locator('[aria-label="Resize left studio drawer"]');
      await leftSplitter.focus();
      await page.keyboard.press('ArrowRight');
      const afterW = (await leftPanel.boundingBox()).width;
      assert.ok(afterW > beforeW, `Expected keyboard splitter resize to grow drawer (${beforeW} -> ${afterW})`);
      await page.keyboard.press('Home');
      const resetW = (await leftPanel.boundingBox()).width;
      assert.equal(Math.round(resetW), 280, 'Home key on splitter should reset default width');

      // Close drawers cleanly
      await page.locator('button[aria-label="Media inspector"]').click();
      await page.locator('button[aria-label="Toggle playlist"]').click();
    });

    // -------------------------------------------------------------------------
    // FLOW 2: Video playback, timecode/remaining toggle, honest telemetry, & REAL Web Audio spectrum
    // -------------------------------------------------------------------------
    await step('2. Video playback, timecode toggle, honest Inspector telemetry, & real Web Audio FFT spectrum', async () => {
      await page.goto(
        `${baseUrl}/?src=${encodeURIComponent('/fixtures/studio-reel-1080p.mp4')}`,
        { waitUntil: 'networkidle' },
      );

      // Wait for video metadata + real decoded dimensions
      await page.waitForFunction(() => {
        const v = document.querySelector('video');
        return v && v.readyState >= 2 && v.videoWidth === 1280 && v.videoHeight === 720 && v.duration > 10;
      });

      // Dynamic window/document title updates with active filename
      assert.equal(await page.title(), 'studio-reel-1080p.mp4 — MediaStrike');

      // Open Inspector and verify honest telemetry (NO "Hardware GPU decode" fabrication & real Size!)
      await page.locator('button[aria-label="Media inspector"]').click();
      await page.waitForSelector('aside[aria-label="Stream inspector and marks"]');
      await page.waitForFunction(() => {
        const vals = Array.from(document.querySelectorAll('.ms-kv-val')).map((el) => el.textContent?.trim());
        return vals.some((v) => v && (v.includes('KB') || v.includes('MB')));
      });

      const inspectorText = await page.locator('aside[aria-label="Stream inspector and marks"]').innerText();
      assert.equal(
        inspectorText.includes('Hardware GPU decode'),
        false,
        'Inspector must NEVER fabricate "Hardware GPU decode" when ffprobe is unavailable',
      );
      assert.ok(inspectorText.includes('1280 × 720'), 'Inspector should display actual decoded resolution');
      assert.ok(inspectorText.includes('studio-reel-1080p.mp4'), 'Inspector should display full filename');

      // Ensure playback progresses and timecode remaining toggle works
      const playBtn = page.locator('.ms-play-hero');
      const isPaused = await page.evaluate(() => document.querySelector('video')?.paused);
      if (isPaused) {
        await playBtn.click();
      }
      await page.waitForFunction(() => (document.querySelector('video')?.currentTime ?? 0) > 0.35);

      const tcBtn = page.locator('.ms-timecode-btn');
      const totalLabel = await tcBtn.innerText();
      assert.ok(totalLabel.includes('0:12'), `Expected total duration 0:12, got: ${totalLabel}`);
      await tcBtn.click();
      const remLabel = await tcBtn.innerText();
      assert.ok(remLabel.includes('−'), `Expected remaining-time minus prefix, got: ${remLabel}`);
      await tcBtn.click();

      // Verify REAL Web Audio AnalyserNode FFT spectrum on audible WAV vs paused vs silent WAV
      // AND verify cross-origin CORS asset streaming (mirrors Tauri http://tauri.localhost -> http://asset.localhost!)
      await page.goto(
        `${baseUrl}/?src=${encodeURIComponent(`${corsBaseUrl}/master-mix-24bit.wav`)}`,
        { waitUntil: 'networkidle' },
      );
      await page.waitForSelector('.ms-audio-stage');
      // Craft Floor check: no eyebrow pill above Audio Stage <h2> heading
      assert.equal(await page.locator('.ms-audio-stage h2.ms-audio-title').count(), 1);
      assert.equal(await page.locator('.ms-audio-stage .ms-badge').count(), 0, 'No eyebrow pill allowed above Audio Stage heading');

      await page.waitForFunction(() => {
        const v = document.querySelector('video');
        return v && v.readyState >= 2 && v.duration > 3;
      });
      if (await page.evaluate(() => document.querySelector('video')?.paused)) {
        await page.locator('.ms-play-hero').click();
      }

      // Wait for real non-zero FFT energy across cross-origin CORS WAV stream
      await page.waitForFunction(() => {
        const el = document.querySelector('.ms-spectrum-bars');
        return el && Number(el.getAttribute('data-spectrum-energy') || '0') > 0;
      }, { timeout: 5000 });
      const liveEnergy = Number(
        await page.locator('.ms-spectrum-bars').getAttribute('data-spectrum-energy'),
      );
      assert.ok(liveEnergy > 0, `Expected real non-zero cross-origin FFT spectrum energy on tone WAV, got ${liveEnergy}`);
      assert.deepEqual(corsWarnings, [], `Unexpected Web Audio CORS zeroing warnings: ${corsWarnings.join(' | ')}`);

      // Pause and verify spectrum drops honestly to 0 (no fake wave motion!)
      await page.locator('.ms-play-hero').click();
      await page.waitForFunction(() => {
        const el = document.querySelector('.ms-spectrum-bars');
        return el && el.getAttribute('data-spectrum-energy') === '0';
      });
      const pausedBarHeights = await page
        .locator('.ms-spectrum-bar')
        .evaluateAll((els) => els.map((e) => e.style.height));
      assert.ok(
        pausedBarHeights.every((h) => h === '4px'),
        `Paused spectrum bars must settle flat at 4px, got: ${pausedBarHeights.slice(0, 5)}`,
      );

      // Load digital silence WAV and verify FFT stays at 0 while actively playing!
      await page.goto(
        `${baseUrl}/?src=${encodeURIComponent('/fixtures/digital-silence.wav')}`,
        { waitUntil: 'networkidle' },
      );
      await page.waitForSelector('.ms-audio-stage');
      if (await page.evaluate(() => document.querySelector('video')?.paused)) {
        await page.locator('.ms-play-hero').click();
      }
      await page.waitForTimeout(350);
      const silentEnergy = Number(
        await page.locator('.ms-spectrum-bars').getAttribute('data-spectrum-energy'),
      );
      assert.equal(silentEnergy, 0, `Digital silence WAV must produce 0 spectrum energy, got ${silentEnergy}`);
    });

    // -------------------------------------------------------------------------
    // FLOW 3: Browser drag-and-drop round-trip (media + .srt + unsupported error recovery)
    // -------------------------------------------------------------------------
    await step('3. Drag-and-drop round-trip (media, .srt captions, and unsupported file recovery)', async () => {
      await page.goto(baseUrl, { waitUntil: 'networkidle' });
      const mp4Bytes = Array.from(fs.readFileSync(fixtures.betaMp4));
      const srtText = fs.readFileSync(fixtures.validSrt, 'utf8');

      // Drop valid MP4 onto app
      await page.evaluate(
        ({ bytes, name }) => {
          const dt = new DataTransfer();
          dt.items.add(new File([new Uint8Array(bytes)], name, { type: 'video/mp4' }));
          const target = document.querySelector('.ms-app');
          target.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }));
        },
        { bytes: mp4Bytes, name: 'interview-cut-02.mp4' },
      );

      await page.waitForFunction(() => document.title === 'interview-cut-02.mp4 — MediaStrike');

      // Drop valid SRT onto active video
      await page.evaluate(
        ({ text, name }) => {
          const dt = new DataTransfer();
          dt.items.add(new File([text], name, { type: 'text/plain' }));
          const target = document.querySelector('.ms-app');
          target.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }));
        },
        { text: srtText, name: 'screening-notes.srt' },
      );

      await page.waitForSelector('button.ms-captions-btn[title*="screening-notes.srt"]');

      // Drop unsupported .txt file -> shows clear error banner WITHOUT breaking playback
      await page.evaluate(() => {
        const dt = new DataTransfer();
        dt.items.add(new File(['hello'], 'readme-notes.txt', { type: 'text/plain' }));
        const target = document.querySelector('.ms-app');
        target.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: dt }));
      });

      await page.waitForSelector('.ms-error-banner[role="alert"]');
      const errMsg = await page.locator('.ms-error-banner').innerText();
      assert.ok(errMsg.toLowerCase().includes('unsupported'), `Expected unsupported format error, got: ${errMsg}`);
      assert.equal(await page.title(), 'interview-cut-02.mp4 — MediaStrike', 'Active track must stay intact after invalid drop');
      await page.locator('.ms-error-banner button[aria-label="Dismiss message"]').click();
    });

    // -------------------------------------------------------------------------
    // FLOW 4: Session queue lifecycle, repeat modes, track-switch subtitle isolation, & confirmed clear
    // -------------------------------------------------------------------------
    await step('4. Queue lifecycle, repeat cycling, subtitle track isolation, & confirmed Clear Queue', async () => {
      await page.goto(baseUrl, { waitUntil: 'networkidle' });
      await page.evaluate(() => localStorage.clear());
      await page.reload({ waitUntil: 'networkidle' });

      // Load 3 local files through the real hidden file input
      const fileInput = page.locator('input[type="file"]:not([webkitdirectory])').first();
      await fileInput.setInputFiles([fixtures.alphaMp4, fixtures.betaMp4, fixtures.toneWav]);
      await page.waitForFunction(() => document.title === 'studio-reel-1080p.mp4 — MediaStrike');

      // Open Queue drawer
      await page.locator('button[aria-label="Toggle playlist"]').click();
      await page.waitForSelector('aside[aria-label="Session queue"]');
      assert.equal(await page.locator('aside[aria-label="Session queue"] .ms-track-item').count(), 3);

      // Verify semantic HTML: zero nested buttons inside interactive roles
      const nestedInteractive = await page.evaluate(() => {
        return document.querySelectorAll('[role="button"] button, button button').length;
      });
      assert.equal(nestedInteractive, 0, 'Must never nest <button> inside [role="button"] or <button>');

      // Filter queue & clear filter
      const queueFilter = page.locator('input[aria-label="Filter queue"]');
      await queueFilter.fill('interview');
      assert.equal(await page.locator('aside[aria-label="Session queue"] .ms-track-item').count(), 1);
      await page.locator('button[aria-label="Clear queue filter"]').click();
      assert.equal(await page.locator('aside[aria-label="Session queue"] .ms-track-item').count(), 3);

      // Load subtitle onto Track 1 + nudge offset +0.2s, then switch to Track 2 -> verify strict isolation!
      const subInput = page.locator('input[accept=".srt,.vtt"]');
      await subInput.setInputFiles(fixtures.validSrt);
      await page.locator('button[aria-label="Media inspector"]').click();
      await page.locator('aside[aria-label="Stream inspector and marks"] button:has-text("+0.1s")').click();
      await page.locator('aside[aria-label="Stream inspector and marks"] button:has-text("+0.1s")').click();
      assert.ok(
        (await page.locator('aside[aria-label="Stream inspector and marks"]').innerText()).includes('+0.20s'),
      );

      // Switch to Track 2 (interview-cut-02.mp4)
      await page.locator('aside[aria-label="Session queue"] button:has-text("interview-cut-02.mp4")').click();
      await page.waitForFunction(() => document.title === 'interview-cut-02.mp4 — MediaStrike');
      await page.waitForFunction(() =>
        (document.querySelector('aside[aria-label="Stream inspector and marks"]')?.textContent ?? '').includes('+0.00s'),
      );
      const inspAfterSwitch = await page.locator('aside[aria-label="Stream inspector and marks"]').innerText();
      assert.ok(inspAfterSwitch.includes('+0.00s'), 'Subtitle offset must reset to +0.0s on track switch');
      assert.equal(
        inspAfterSwitch.includes('screening-notes.srt'),
        false,
        'Track 1 subtitle must NEVER leak onto Track 2',
      );

      // Verify Captions popover sync buttons are disabled when no subtitle track is active!
      await page.locator('button.ms-captions-btn').click();
      const popoverMinusDisabled = await page.locator('.ms-popover button:has-text("−0.1s")').isDisabled();
      const popoverPlusDisabled = await page.locator('.ms-popover button:has-text("+0.1s")').isDisabled();
      assert.equal(popoverMinusDisabled, true, 'Popover −0.1s button must be disabled with no active subtitle');
      assert.equal(popoverPlusDisabled, true, 'Popover +0.1s button must be disabled with no active subtitle');
      await page.keyboard.press('Escape');

      // Reorder: Move Track 2 (index 1) up to index 0
      await page.locator('.ms-queue-row').nth(1).hover();
      await button('Move interview-cut-02.mp4 up').click();
      const firstQueueName = await page
        .locator('aside[aria-label="Session queue"] .ms-track-name')
        .first()
        .innerText();
      assert.equal(firstQueueName, 'interview-cut-02.mp4');

      // Remove 3rd track (master-mix-24bit.wav)
      await page.locator('.ms-queue-row').nth(2).hover();
      await button('Remove master-mix-24bit.wav from queue').click();
      assert.equal(await page.locator('aside[aria-label="Session queue"] .ms-track-item').count(), 2);

      // Repeat mode cycling via R key & end-of-stream transitions
      await page.locator('aside[aria-label="Session queue"] button:has-text("studio-reel-1080p.mp4")').click();
      await page.waitForFunction(() => document.title === 'studio-reel-1080p.mp4 — MediaStrike');
      await page.keyboard.press('r'); // off -> all
      assert.ok(await page.locator('button[aria-label="Repeat all"]').isVisible());
      // Dispatch ended event on last track under Repeat All -> wraps to index 0 (interview-cut-02.mp4)
      await page.evaluate(() => document.querySelector('video')?.dispatchEvent(new Event('ended')));
      await page.waitForFunction(() => document.title === 'interview-cut-02.mp4 — MediaStrike');

      await page.keyboard.press('r'); // all -> one
      assert.ok(await page.locator('button[aria-label="Repeat one"]').isVisible());
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 2;
          v.dispatchEvent(new Event('ended'));
        }
      });
      await page.waitForFunction(() => (document.querySelector('video')?.currentTime ?? 9) < 0.5);
      assert.equal(await page.title(), 'interview-cut-02.mp4 — MediaStrike', 'Repeat one stays on current track');

      await page.keyboard.press('r'); // one -> off
      assert.ok(await page.locator('button[aria-label="Repeat off"]').isVisible());

      // Confirmed Clear Queue (must NOT immediately destroy queue!)
      await page.locator('button[aria-label="Clear session queue"]').click();
      await page.waitForSelector('.ms-confirm-bar');
      assert.equal(await page.locator('aside[aria-label="Session queue"] .ms-track-item').count(), 2);
      await page.locator('.ms-confirm-bar button:has-text("Cancel")').click();
      assert.equal(await page.locator('.ms-confirm-bar').count(), 0);

      await page.locator('button[aria-label="Clear session queue"]').click();
      await page.locator('.ms-confirm-bar button:has-text("Clear queue")').click();
      await page.waitForSelector('.ms-empty-card');
      assert.equal(await page.title(), 'MediaStrike');
    });

    // -------------------------------------------------------------------------
    // FLOW 5: Subtitle lifecycle (.srt, .vtt, video-anchored cue, ±0.1s sync parity, C toggle, malformed)
    // -------------------------------------------------------------------------
    await step('5. Subtitle lifecycle (.srt/.vtt, video-anchored cue, ±0.1s sync parity, C toggle, malformed)', async () => {
      await page.evaluate(() => localStorage.clear());
      await page.goto(
        `${baseUrl}/?src=${encodeURIComponent('/fixtures/studio-reel-1080p.mp4')}&srt=${encodeURIComponent('/fixtures/screening-notes.srt')}`,
        { waitUntil: 'networkidle' },
      );
      await page.waitForFunction(() => {
        const v = document.querySelector('video');
        return v && v.readyState >= 2 && v.duration > 10;
      });

      // Pause & seek to 1.2s -> Cue 1 visible and anchored INSIDE the rendered video frame box!
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.pause();
          v.currentTime = 1.2;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.waitForSelector('.ms-subtitle-overlay');
      const cueText = await page.locator('.ms-subtitle-overlay').innerText();
      assert.ok(cueText.includes('Color grade pass 02'), `Expected Cue 1 text, got: ${cueText}`);

      const videoBox = await page.locator('video.ms-video-el').boundingBox();
      const subBox = await page.locator('.ms-subtitle-overlay').boundingBox();
      assert.ok(videoBox && subBox, 'Expected video and subtitle bounding boxes');
      assert.ok(
        subBox.y + subBox.height <= videoBox.y + videoBox.height + 2,
        `Subtitle must stay anchored inside rendered video frame (sub bottom ${subBox.y + subBox.height} <= video bottom ${videoBox.y + videoBox.height})`,
      );

      // Sync offset parity between Inspector and Captions popover (+0.1s in each = +0.2s)
      await page.locator('button[aria-label="Media inspector"]').click();
      await page.locator('aside[aria-label="Stream inspector and marks"] button:has-text("+0.1s")').click();
      await page.locator('button.ms-captions-btn').click();
      await page.locator('.ms-popover button:has-text("+0.1s")').click();
      assert.ok((await page.locator('.ms-popover-sync').innerText()).includes('+0.20s'));
      await page.keyboard.press('Escape');
      assert.ok(
        (await page.locator('aside[aria-label="Stream inspector and marks"]').innerText()).includes('+0.20s'),
      );

      // With +0.2s offset, Cue 1 (0.5s..2.5s) is hidden at 0.6s and visible at 0.8s
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 0.6;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.locator('.ms-subtitle-overlay').waitFor({ state: 'detached' });
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 0.8;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.waitForSelector('.ms-subtitle-overlay');

      // Toggle off & on via C shortcut
      await page.keyboard.press('c');
      await page.locator('.ms-subtitle-overlay').waitFor({ state: 'detached' });
      await page.keyboard.press('c');
      await page.waitForSelector('.ms-subtitle-overlay');

      // Load valid .vtt track
      const subInput = page.locator('input[accept=".srt,.vtt"]');
      await subInput.setInputFiles(fixtures.validVtt);
      await page.waitForFunction(() =>
        document.querySelector('.ms-subtitle-overlay')?.textContent?.includes('WebVTT secondary'),
      );

      // Load malformed .srt -> error alert shown while valid playback & VTT caption survive!
      await subInput.setInputFiles(fixtures.brokenSrt);
      await page.waitForSelector('.ms-error-banner[role="alert"]');
      assert.ok(
        (await page.locator('.ms-subtitle-overlay').innerText()).includes('WebVTT secondary'),
        'Malformed subtitle must not erase active valid caption track',
      );
      await page.locator('.ms-error-banner button[aria-label="Dismiss message"]').click();
    });

    // -------------------------------------------------------------------------
    // FLOW 6: Review tooling (A-B loop wrap, bookmarks via mouse/keyboard/diamond, frame step, speed cycle)
    // -------------------------------------------------------------------------
    await step('6. Review tooling: A-B loop wrap, clickable timeline bookmarks, +/-1 frame step, & speed cycle', async () => {
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.pause();
          v.currentTime = 1.5;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.keyboard.press('[');
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 3.2;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.keyboard.press(']');

      // Verify identical precision in TransportDeck and Inspector
      const deckAb = await button('A–B loop').getAttribute('title');
      const inspText = await page.locator('aside[aria-label="Stream inspector and marks"]').innerText();
      assert.ok(deckAb.includes('0:01.5') && deckAb.includes('0:03.2'), `Unexpected deck A-B label: ${deckAb}`);
      assert.ok(inspText.includes('0:01.5') && inspText.includes('0:03.2'), 'Inspector A-B precision must match deck');

      // Wrap past point B -> snaps back to point A (~1.5s)
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 3.4;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      const wrappedTime = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.ok(Math.abs(wrappedTime - 1.5) < 0.15, `Expected A-B wrap to 1.5s, got ${wrappedTime}`);
      await page.keyboard.press('\\');

      // Add bookmark at 4.5s, jump away, then click the INTERACTIVE timeline diamond to jump back!
      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 4.5;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.keyboard.press('b');
      await page.waitForSelector('button.ms-scrub-mark');

      // ARIA integrity: NO interactive <button> nested inside role="slider"!
      const sliderNestedButtons = await page.evaluate(
        () => document.querySelectorAll('[role="slider"] button').length,
      );
      assert.equal(sliderNestedButtons, 0, 'Bookmark buttons must live outside role="slider"');

      await page.evaluate(() => {
        const v = document.querySelector('video');
        if (v) {
          v.currentTime = 0.5;
          v.dispatchEvent(new Event('timeupdate'));
        }
      });
      await page.locator('button.ms-scrub-mark').first().click();
      const jumpedTime = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.ok(Math.abs(jumpedTime - 4.5) < 0.15, `Clicking timeline diamond must seek to 4.5s, got ${jumpedTime}`);

      // Delete bookmark from Inspector
      await page.locator('button[aria-label="Remove Mark 1"]').click();
      assert.equal(await page.locator('button.ms-scrub-mark').count(), 0);

      // Single-frame step forward (.) and backward (,)
      const beforeFrame = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      await page.keyboard.press('.');
      const afterFwd = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.ok(afterFwd > beforeFrame + 0.01 && afterFwd < beforeFrame + 0.1, `Frame step +1 failed: ${beforeFrame} -> ${afterFwd}`);
      await page.keyboard.press(',');
      const afterBack = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.ok(Math.abs(afterBack - beforeFrame) < 0.02, `Frame step -1 failed: ${afterFwd} -> ${afterBack}`);

      // Speed preset cycle (S key covers full STUDIO_SPEEDS without skipping 1.0x/1.25x!)
      const expectedCycle = ['1.25×', '1.5×', '2.0×', '0.5×', '0.75×', '1.0×'];
      for (const expected of expectedCycle) {
        await page.keyboard.press('s');
        const btnText = await page.locator('.ms-popover-anchor button[aria-haspopup="menu"]').first().innerText();
        assert.equal(btnText.trim(), expected, `Expected speed cycle step ${expected}, got ${btnText.trim()}`);
      }
    });

    // -------------------------------------------------------------------------
    // FLOW 7: Keyboard accessibility & modal isolation smoke
    // -------------------------------------------------------------------------
    await step('7. Keyboard a11y: single ±5s slider seek (no double-seek), ARIA menus, & native <dialog> isolation', async () => {
      // Seek to 1.0s, wait for React slider state to commit, focus slider, press ArrowRight -> 6.0s (NOT 11.0s!)
      await page.evaluate(
        () =>
          new Promise((resolve) => {
            const v = document.querySelector('video');
            if (!v) return resolve();
            v.pause();
            if (Math.abs(v.currentTime - 1.0) < 0.05) {
              v.dispatchEvent(new Event('timeupdate'));
              return resolve();
            }
            const done = () => {
              v.dispatchEvent(new Event('timeupdate'));
              resolve();
            };
            v.addEventListener('seeked', done, { once: true });
            v.currentTime = 1.0;
          }),
      );
      await page.waitForFunction(
        () =>
          Math.abs(
            Number(document.querySelector('[role="slider"][aria-label="Playback timeline"]')?.getAttribute('aria-valuenow') ?? -1) -
              1.0,
          ) < 0.25,
      );
      const slider = page.locator('[role="slider"][aria-label="Playback timeline"]');
      await slider.focus();
      await page.keyboard.press('ArrowRight');
      await page.waitForFunction(() => Math.abs((document.querySelector('video')?.currentTime ?? 0) - 6.0) < 0.25);
      const afterSliderRight = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.ok(
        Math.abs(afterSliderRight - 6.0) < 0.25,
        `ScrubTimeline ArrowRight must seek exactly +5s (1.0 -> 6.0), got ${afterSliderRight}`,
      );

      // ARIA menu keyboard navigation (ArrowDown + Escape restores focus to trigger)
      const speedTrigger = page.locator('.ms-popover-anchor button[aria-haspopup="menu"]').first();
      await speedTrigger.focus();
      await page.keyboard.press('ArrowDown');
      await page.waitForSelector('.ms-popover[role="menu"]');
      await page.keyboard.press('ArrowDown');
      const focusedRole = await page.evaluate(() => document.activeElement?.getAttribute('role'));
      assert.equal(focusedRole, 'menuitemradio', 'ArrowDown inside Speed menu should focus menuitemradio');
      await page.keyboard.press('Escape');
      await page.waitForSelector('.ms-popover[role="menu"]', { state: 'detached' });
      assert.equal(await page.locator('.ms-popover[role="menu"]').count(), 0);
      const restoredToTrigger = await speedTrigger.evaluate((el) => document.activeElement === el);
      assert.equal(restoredToTrigger, true, 'Escape from menu must restore focus to trigger button');

      // Keyboard-only user reaches and triggers +0.1s inside Captions popover via Tab (zero mouse clicks!)
      const captionsTrigger = page.locator('button.ms-captions-btn');
      await captionsTrigger.focus();
      await page.keyboard.press('ArrowDown');
      await page.waitForSelector('.ms-popover[role="dialog"]');
      let reachedPlusSync = false;
      for (let stepIdx = 0; stepIdx < 12; stepIdx++) {
        await page.keyboard.press('Tab');
        const label = await page.evaluate(() => document.activeElement?.getAttribute('aria-label') || '');
        if (label === 'Shift captions 0.1 seconds later') {
          reachedPlusSync = true;
          break;
        }
      }
      assert.equal(reachedPlusSync, true, 'Keyboard Tab navigation must reach +0.1s sync button in Captions popover');
      await page.keyboard.press('Enter');
      assert.ok((await page.locator('.ms-popover-sync').innerText()).includes('+0.10s'));
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('.ms-popover[role="dialog"]').count(), 0);
      assert.equal(
        await captionsTrigger.evaluate((el) => document.activeElement === el),
        true,
        'Escape from Captions popover must restore focus to Captions trigger',
      );

      // Volume slider focus must NOT trap global Space/K/B shortcuts
      const volSlider = page.locator('input[type="range"][aria-label="Volume"]');
      await volSlider.focus();
      await page.keyboard.press('b');
      assert.equal(await page.locator('button.ms-scrub-mark').count(), 1, 'B shortcut must still fire while Volume slider is focused');
      await page.locator('button[aria-label="Remove Mark 1"]').click();

      // Native <dialog> Shortcuts modal: blocks global playback/bookmark shortcuts behind modal!
      await page.locator('button[aria-label="Keyboard shortcuts"]').click();
      await page.waitForSelector('dialog.ms-dialog[open]');
      assert.ok((await page.locator('h1').count()) <= 1, 'Modal must not create a duplicate <h1> landmark');
      const timeBeforeModalKeys = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      await page.keyboard.press('b');
      await page.keyboard.press('l');
      await page.keyboard.press('k');
      const timeAfterModalKeys = await page.evaluate(() => document.querySelector('video')?.currentTime ?? 0);
      assert.equal(await page.locator('button.ms-scrub-mark').count(), 0, 'B key must NOT add bookmark behind open modal');
      assert.ok(
        Math.abs(timeAfterModalKeys - timeBeforeModalKeys) < 0.05,
        'L/K keys must NOT seek or play behind open modal',
      );
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('dialog.ms-dialog[open]').count(), 0, 'Escape closes native <dialog>');

      // Native <dialog> About modal: verify flattened structure (zero nested .ms-card)
      await page.locator('button[aria-label="About MediaStrike"]').click();
      await page.waitForSelector('dialog.ms-dialog[open]');
      assert.equal(await page.locator('dialog.ms-dialog .ms-card').count(), 0, 'About modal must have zero nested .ms-card');
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('dialog.ms-dialog[open]').count(), 0);

      // Search input suppresses global shortcuts
      await page.locator('button[aria-label="Toggle playlist"]').click();
      const qFilter = page.locator('input[aria-label="Filter queue"]');
      await qFilter.click();
      await page.keyboard.type('bsk');
      assert.equal(await page.locator('button.ms-scrub-mark').count(), 0, 'Typing "b" in filter must not add bookmark');
      await page.keyboard.press('Escape');
    });

    // -------------------------------------------------------------------------
    // FLOW 8: Focus view (button / Escape / F11) & session persistence round-trip
    // -------------------------------------------------------------------------
    await step('8. Focus view transitions (button / Escape / F11) & session preference persistence', async () => {
      // Enter Focus view via canonical transport button
      await page.locator('button[aria-label="Focus theater view"]').click();
      assert.equal(await page.locator('.ms-topbar').count(), 0, 'Topbar hidden in Focus view');
      assert.equal(await page.locator('.ms-side-panel').count(), 0, 'Drawers hidden in Focus view');
      assert.ok(await page.locator('button[aria-label="Exit focus view"]').isVisible());

      // Exit Focus view via Escape
      await page.keyboard.press('Escape');
      await page.waitForSelector('.ms-topbar');
      assert.ok(await page.locator('aside[aria-label="Session queue"]').isVisible(), 'Prior Queue drawer restored');

      // Toggle Focus view via F11
      await page.keyboard.press('F11');
      assert.equal(await page.locator('.ms-topbar').count(), 0);
      await page.keyboard.press('F11');
      await page.waitForSelector('.ms-topbar');

      // Persist speed=1.25 and Inspector open across reload
      await page.keyboard.press('s'); // 1.0x -> 1.25x
      await page.reload({ waitUntil: 'networkidle' });
      await page.waitForSelector('.ms-topbar');
      const restoredSpeed = await page.locator('.ms-popover-anchor button[aria-haspopup="menu"]').first().innerText();
      assert.equal(restoredSpeed.trim(), '1.25×', `Expected persisted speed 1.25× after reload, got ${restoredSpeed}`);
      assert.ok(
        await page.locator('aside[aria-label="Stream inspector and marks"]').isVisible(),
        'Expected persisted Inspector panel to restore on reload',
      );
    });

    // -------------------------------------------------------------------------
    // FLOW 9: Virtualized >60-item scrolled-then-filtered queue (zero blank-list bug)
    // -------------------------------------------------------------------------
    await step('9. Virtualized 110-item queue scrolled to bottom then filtered to 75 items stays visible', async () => {
      await page.evaluate(() => localStorage.clear());
      const params = new URLSearchParams();
      for (let i = 1; i <= 75; i++) {
        params.append('src', `/fixtures/studio-reel-1080p.mp4?take=${i}`);
      }
      for (let i = 1; i <= 35; i++) {
        params.append('src', `/fixtures/interview-cut-02.mp4?cut=${i}`);
      }
      await page.goto(`${baseUrl}/?${params.toString()}`, { waitUntil: 'networkidle' });
      await page.locator('button[aria-label="Toggle playlist"]').click();
      await page.waitForSelector('aside[aria-label="Session queue"]');

      // Scroll virtualized 110-item queue all the way to the bottom
      const scroller = page.locator('aside[aria-label="Session queue"] .ms-panel-scroll');
      await scroller.evaluate((el) => {
        el.scrollTop = el.scrollHeight;
        el.dispatchEvent(new Event('scroll'));
      });
      await page.waitForTimeout(80);

      // Filter down to 75 items (still > 60 virtualization threshold!) -> must clamp scrollTop and render rows!
      await page.locator('input[aria-label="Filter queue"]').fill('studio-reel');
      await page.waitForTimeout(100);
      const renderedRows = await page.locator('aside[aria-label="Session queue"] .ms-track-item').count();
      assert.ok(renderedRows > 0, `Filtered virtualized queue must never render empty (got ${renderedRows} rows)`);
      assert.ok(
        (await page.locator('aside[aria-label="Session queue"] .ms-subbar').innerText()).includes('75 of 110'),
      );
    });

    await step('10. Library, folder breadcrumb, thumbnail metadata, sort, search and persistent resume', async () => {
      await page.evaluate(() => localStorage.clear());
      await page.goto(baseUrl, { waitUntil: 'networkidle' });
      await button('Media library').click();
      const picker = page.waitForEvent('filechooser');
      await button('Open folder').click();
      await (await picker).setFiles(tmpDir);
      await page.waitForSelector('.ms-grid .ms-thumbnail img');
      assert.equal(await page.locator('.ms-grid .ms-media-card').count(), 4);
      assert.ok((await page.locator('[aria-label="Folder breadcrumb"]').innerText()).includes(path.basename(tmpDir)));
      await page.waitForFunction(() => [...document.querySelectorAll('.ms-duration')].every((el) => !el.innerText.includes('–')));
      await page.getByLabel('Sort by', { exact: true }).selectOption('Duration');
      assert.equal(await page.locator('.ms-grid .ms-duration').first().innerText(), '00:03');
      await button('Sort descending').click();
      assert.equal(await page.locator('.ms-grid .ms-duration').first().innerText(), '00:12');
      await page.getByLabel('Search library').fill('studio-reel');
      assert.equal(await page.locator('.ms-grid .ms-media-card').count(), 1);
      await checkLayout();
      await page.locator('.ms-grid .ms-media-card').click();
      await page.waitForFunction(() => document.querySelector('video')?.currentTime > 0);
      assert.equal(await page.locator('.ms-library').count(), 0);
      await page.evaluate(() => {
        const v = document.querySelector('video');
        v.pause();
        v.currentTime = 6;
      });
      await page.waitForFunction(() => document.querySelector('.ms-timecode-btn').innerText.includes('00:06'));
      await button('Media library').click();
      await page.waitForSelector('.ms-shelf progress');
      assert.ok(Math.abs(await page.locator('.ms-shelf progress').evaluate((p) => p.position) - 0.5) < 0.01);
      await page.reload({ waitUntil: 'networkidle' });
      await page.locator('input[webkitdirectory]').setInputFiles(tmpDir);
      await page.locator('.ms-shelf .ms-media-card').click();
      await page.waitForFunction(() => document.querySelector('video')?.currentTime >= 6);
      assert.ok(await page.evaluate(() => document.querySelector('video').currentTime < 8));
      await button('Stop').click();
      await page.waitForFunction(() => document.querySelector('video')?.paused && !document.querySelector('video').currentTime);
    });

    await step('11. Real Web Audio bands, preset gain, bypass and video filters, crop, aspect and reset', async () => {
      await page.addInitScript(() => {
        const create = AudioContext.prototype.createBiquadFilter;
        window.filters = [];
        AudioContext.prototype.createBiquadFilter = function () {
          const filter = create.call(this);
          window.filters.push(filter);
          return filter;
        };
      });
      await page.goto(baseUrl + '/?src=/fixtures/studio-reel-1080p.mp4', { waitUntil: 'networkidle' });
      await page.waitForFunction(() => window.filters.length === 10);
      assert.deepEqual(await page.evaluate(() => window.filters.map((node) => node.frequency.value)),
        [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]);
      await button('Audio EQ & video effects').click();
      assert.equal(await page.locator('.ms-bands input').count(), 10);
      await page.getByLabel('Equalizer preset').selectOption('Cinema');
      await page.waitForFunction(() => window.filters[0].gain.value > 5.9);
      await page.getByRole('switch', { name: 'Enable equalizer' }).click();
      await page.waitForFunction(() => window.filters[0].gain.value < 0.01);
      await button('Reset EQ').click();
      await checkLayout();
      await button('Video effects').click();
      await page.getByRole('slider', { name: 'Brightness' }).fill('135');
      await page.getByRole('slider', { name: 'Crop zoom' }).fill('20');
      await button('Flip horizontal').click();
      await page.getByLabel('Aspect ratio').selectOption('4:3');
      const video = page.locator('video.ms-video-el');
      assert.ok((await video.evaluate((v) => v.style.filter)).includes('135%'));
      assert.ok((await video.evaluate((v) => v.style.transform)).includes('-1'));
      const box = await page.locator('.ms-video-picture-box').boundingBox();
      assert.ok(Math.abs(box.width / box.height - 4 / 3) < 0.01);
      await button('Reset video').click();
      assert.equal(await page.getByRole('slider', { name: 'Brightness' }).inputValue(), '100');
      await button('Close effects').click();
    });

    await step('12. Offscreen hover frame, real PNG download, subtitle nudges, cue list and style', async () => {
      await page.evaluate(() => {
        const v = document.querySelector('video');
        v.pause();
        v.currentTime = 1.2;
      });
      await page.locator('.ms-scrub-container').hover();
      await page.waitForSelector('.ms-scrub-tooltip canvas:visible');
      const colors = await page.locator('.ms-scrub-tooltip canvas').evaluate((canvas) => {
        const pixels = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
        return new Set(new Uint32Array(pixels.buffer)).size;
      });
      assert.ok(colors > 40, `Expected a decoded preview, found ${colors} colors`);
      assert.ok(Math.abs(await page.evaluate(() => document.querySelector('video').currentTime) - 1.2) < 0.01);
      const download = page.waitForEvent('download');
      await page.keyboard.press('Shift+s');
      const shot = await download;
      const png = fs.readFileSync(await shot.path());
      assert.ok(shot.suggestedFilename().endsWith('.png'));
      assert.equal(png.subarray(1, 4).toString(), 'PNG');
      assert.equal(png.readUInt32BE(16), 1280);
      assert.equal(png.readUInt32BE(20), 720);
      await button('Subtitles & sync').click();
      await page.locator('input[accept=".srt,.vtt"]').setInputFiles(fixtures.validSrt);
      await page.waitForSelector('.ms-cue[aria-current="true"]');
      await button('+50 ms').click();
      assert.equal(await page.getByRole('slider', { name: 'Subtitle delay' }).inputValue(), '0.05');
      await button('−50 ms').click();
      await page.getByRole('slider', { name: 'Font size' }).fill('29');
      await page.getByRole('slider', { name: 'Background opacity' }).fill('40');
      assert.deepEqual(await page.locator('.ms-subtitle-overlay').evaluate((el) => {
        const style = getComputedStyle(el);
        return [style.fontSize, style.backgroundColor];
      }), ['29px', 'rgba(0, 0, 0, 0.4)']);
      await page.locator('.ms-cue').last().click();
      await page.waitForFunction(() => document.querySelector('.ms-subtitle-overlay')?.textContent.includes('Cue two'));
      await checkLayout();
      await button('Close effects').click();
    });

    await step('13. Command menu, network URL rejection, HTTP playback, shuffle and real HLS decoding', async () => {
      await button('Command menu').click();
      await page.locator('dialog[open]').getByRole('button', { name: /^Network stream/ }).click();
      await page.getByLabel('Media URL').fill('javascript:alert(1)');
      await button('Open stream').click();
      await page.waitForSelector('dialog [role="alert"]');
      await page.getByLabel('Media URL').fill(baseUrl + '/fixtures/interview-cut-02.mp4?name=demo');
      await button('Open stream').click();
      await page.waitForFunction(() => document.title.startsWith('interview-cut') && document.querySelector('video')?.currentTime > 0);
      await button('Toggle playlist').click();
      await button('Shuffle').click();
      await button('Next track').click();
      await page.waitForFunction(() => document.title.startsWith('studio-reel'));
      await button('Shuffle').click();
      await page.keyboard.press('Control+n');
      await page.getByLabel('Media URL').fill(baseUrl + '/fixtures/stream.m3u8');
      await button('Open stream').click();
      await page.waitForFunction(() => document.title.startsWith('stream.m3u8') && document.querySelector('video')?.currentTime > 0.05);
      assert.equal(await page.locator('video').evaluate((el) => el.videoWidth), 1280);
      assert.equal(await page.locator('.ms-error-banner').count(), 0);
      await checkLayout();
    });

    await step('14. Light and dark theme persistence, focus mode and responsive controls', async () => {
      await button('Switch to light theme').click();
      assert.equal(await page.locator('.ms-app').evaluate((el) => getComputedStyle(el).getPropertyValue('--ms-accent').trim()), '#c2410c');
      await page.reload({ waitUntil: 'networkidle' });
      assert.equal(await page.locator('.ms-app').getAttribute('data-theme'), 'light');
      await button('Settings').click();
      await button('Use dark theme').click();
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('.ms-app').getAttribute('data-theme'), 'dark');
      await button('Focus theater view').click();
      assert.equal(await page.locator('.ms-rail, .ms-topbar, .ms-side-panel').count(), 0);
      await checkLayout();
      await button('Exit focus view').click();
      for (const width of [1440, 1024, 880, 390]) {
        await page.setViewportSize({ width, height: width === 880 ? 560 : 840 });
        await button('Media library').click();
        await checkLayout();
        await button('Now playing').click();
        await button('Audio EQ & video effects').click();
        await checkLayout();
        await button('Close effects').click();
        await checkLayout();
      }
    });

    await step('15. WebM and MP3 streams keep playing when the Web Audio source is unavailable', async () => {
      await page.setViewportSize({ width: 1100, height: 720 });
      await page.evaluate(() => {
        AudioContext.prototype.createMediaElementSource = () => {
          throw new DOMException('Unavailable for this source', 'NotSupportedError');
        };
      });
      execFileSync('ffmpeg', ['-y', '-v', 'error', '-i', fixtures.betaMp4,
        '-vf', 'scale=480:270', '-c:v', 'libvpx', '-deadline', 'realtime', '-an', path.join(tmpDir, 'test.webm')]);
      execFileSync('ffmpeg', ['-y', '-v', 'error', '-i', fixtures.toneWav, path.join(tmpDir, 'test.mp3')]);
      for (const ext of ['webm', 'mp3']) {
        await button('Network stream').click();
        await page.getByLabel('Media URL').fill(baseUrl + '/fixtures/test.' + ext);
        await button('Open stream').click();
        await page.waitForFunction((name) => document.title.startsWith(name) &&
          document.querySelector('video')?.currentTime > 0.2, 'test.' + ext);
        await button('Audio EQ & video effects').click();
        await page.locator('.ms-effects [role="status"]').waitFor();
        await checkLayout();
        await button('Close effects').click();
      }
      await page.waitForSelector('.ms-audio-stage');
      await button('About MediaStrike').click();
      assert.ok((await page.locator('dialog[open]').innerText()).includes('Desktop bridge unavailable in browser'));
      await page.keyboard.press('Escape');
    });

    assert.deepEqual(corsWarnings, [], `Unexpected CORS warnings: ${corsWarnings.join(' | ')}`);
    assert.deepEqual(consoleErrors, [], `Unexpected console errors: ${consoleErrors.join(' | ')}`);
    assert.deepEqual(pageErrors, [], `Unexpected runtime page errors: ${pageErrors.join(' | ')}`);

    console.log(`\nALL ${results.length}/${results.length} E2E SMOKE FLOWS PASSED (0 console/page/CORS errors).`);
  } finally {
    if (browser) await browser.close();
    server.close();
    corsServer.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

runTests().catch((err) => {
  console.error('\nE2E SMOKE SUITE FAILED:', err);
  process.exit(1);
});
