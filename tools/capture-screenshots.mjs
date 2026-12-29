/**
 * Fresh live screenshot capture harness for MediaStrike (docs/screenshots/ & docs/assets/).
 * Renders genuine decoded H.264 video frames, live Web Audio AnalyserNode FFT spectrum,
 * video-anchored SRT captions, flattened Inspector, native <dialog> modals, and 880x560 min viewport.
 */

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
const SCREENSHOTS_DIR = path.join(REPO_ROOT, 'docs', 'screenshots');
const ASSETS_DIR = path.join(REPO_ROOT, 'docs', 'assets');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.mp4': 'video/mp4',
  '.wav': 'audio/wav',
  '.srt': 'text/plain; charset=utf-8',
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
  throw new Error('No Chromium/Chrome/Edge browser executable found');
}

function buildRichWavBuffer(durationSecs = 14, sampleRate = 48000) {
  const numChannels = 2;
  const bitsPerSample = 16;
  const numSamples = Math.floor(durationSecs * sampleRate);
  const blockAlign = (numChannels * bitsPerSample) / 8;
  const dataSize = numSamples * blockAlign;
  const buf = Buffer.alloc(44 + dataSize);

  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(numChannels, 22);
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * blockAlign, 28);
  buf.writeUInt16LE(blockAlign, 32);
  buf.writeUInt16LE(bitsPerSample, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);

  // Full-spectrum studio chord spanning 80 Hz – 12 kHz for authentic logarithmic FFT response
  const partials = [
    { f: 82.4, a: 0.16 },
    { f: 130.8, a: 0.15 },
    { f: 220, a: 0.14 },
    { f: 349.2, a: 0.13 },
    { f: 523.25, a: 0.12 },
    { f: 880, a: 0.11 },
    { f: 1480, a: 0.10 },
    { f: 2489, a: 0.09 },
    { f: 4186, a: 0.08 },
    { f: 6800, a: 0.07 },
    { f: 10200, a: 0.06 },
  ];

  for (let i = 0; i < numSamples; i++) {
    const t = i / sampleRate;
    const pulse = 0.72 + 0.28 * Math.sin(2 * Math.PI * 1.2 * t);
    let sample = 0;
    for (let p = 0; p < partials.length; p++) {
      const mod = 0.75 + 0.25 * Math.sin(2 * Math.PI * (0.4 + p * 0.23) * t);
      sample += Math.sin(2 * Math.PI * partials[p].f * t) * partials[p].a * mod;
    }
    const v = Math.max(-32767, Math.min(32767, Math.round(sample * pulse * 32767)));
    const offset = 44 + i * blockAlign;
    buf.writeInt16LE(v, offset);
    buf.writeInt16LE(v, offset + 2);
  }
  return buf;
}

/** Render a crisp 1920x1080 studio grading frame PNG in headless Chromium, then encode real 12s MP4 via ffmpeg */
async function generateCinemaFixtures(browser, tmpDir) {
  fs.mkdirSync(tmpDir, { recursive: true });
  const slatePng = path.join(tmpDir, 'cinema-slate.png');

  const slatePage = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  await slatePage.setContent(`
    <!doctype html>
    <html>
      <body style="margin:0;width:1920px;height:1080px;overflow:hidden;background:#080d16;font-family:'Segoe UI',system-ui,sans-serif;position:relative;">
        <svg viewBox="0 0 1920 1080" width="1920" height="1080" xmlns="http://www.w3.org/2000/svg">
          <defs>
            <radialGradient id="gTeal" cx="35%" cy="34%" r="48%">
              <stop offset="0%" stop-color="#197278" stop-opacity="0.58"/>
              <stop offset="65%" stop-color="#0d2336" stop-opacity="0.22"/>
              <stop offset="100%" stop-color="#080d16" stop-opacity="0"/>
            </radialGradient>
            <radialGradient id="gAmber" cx="69%" cy="31%" r="42%">
              <stop offset="0%" stop-color="#c2591a" stop-opacity="0.48"/>
              <stop offset="60%" stop-color="#3a1c12" stop-opacity="0.16"/>
              <stop offset="100%" stop-color="#080d16" stop-opacity="0"/>
            </radialGradient>
            <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#070c14"/>
              <stop offset="52%" stop-color="#0d1726"/>
              <stop offset="100%" stop-color="#06090f"/>
            </linearGradient>
            <linearGradient id="m1" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#142336"/>
              <stop offset="100%" stop-color="#0a121e"/>
            </linearGradient>
            <linearGradient id="m2" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#101b2b"/>
              <stop offset="100%" stop-color="#080e18"/>
            </linearGradient>
            <linearGradient id="waveCyan" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stop-color="#38c3e0" stop-opacity="0"/>
              <stop offset="32%" stop-color="#38c3e0" stop-opacity="0.72"/>
              <stop offset="68%" stop-color="#f97316" stop-opacity="0.65"/>
              <stop offset="100%" stop-color="#f97316" stop-opacity="0"/>
            </linearGradient>
          </defs>
          <rect width="1920" height="1080" fill="url(#sky)"/>
          <rect width="1920" height="1080" fill="url(#gTeal)"/>
          <rect width="1920" height="1080" fill="url(#gAmber)"/>
          <circle cx="960" cy="495" r="290" fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="1.5" stroke-dasharray="4 8"/>
          <circle cx="960" cy="495" r="190" fill="none" stroke="rgba(56,195,224,0.12)" stroke-width="1"/>
          <polygon points="0,780 280,475 560,625 910,385 1290,615 1610,435 1920,665 1920,1080 0,1080" fill="url(#m1)"/>
          <polygon points="0,840 420,580 790,715 1170,540 1560,705 1920,595 1920,1080 0,1080" fill="url(#m2)"/>
          <path d="M 0 835 Q 480 770 960 830 T 1920 820" fill="none" stroke="url(#waveCyan)" stroke-width="2.5"/>
          <path d="M 0 875 Q 520 835 1020 870 T 1920 860" fill="none" stroke="url(#waveCyan)" stroke-width="1.4" opacity="0.55"/>
          <!-- Optical Framing Marks -->
          <g stroke="rgba(244,246,250,0.34)" stroke-width="2" fill="none">
            <path d="M 78 128 L 78 78 L 128 78"/>
            <path d="M 1792 78 L 1842 78 L 1842 128"/>
            <path d="M 78 952 L 78 1002 L 128 1002"/>
            <path d="M 1792 1002 L 1842 1002 L 1842 952"/>
          </g>
          <text x="112" y="124" fill="#9fb0c8" font-size="22" font-family="Consolas, monospace" letter-spacing="2">REC 709 · 1920×1080 · 24.00 FPS · H.264 / AAC</text>
          <text x="112" y="176" fill="#eef2f8" font-size="38" font-weight="600" letter-spacing="1.5">STUDIO REEL 02 — NIGHT HORIZON GRADE</text>
          <text x="1808" y="124" text-anchor="end" fill="#9fb0c8" font-size="22" font-family="Consolas, monospace" letter-spacing="2">TC 00:00:05:06</text>
        </svg>
      </body>
    </html>
  `);
  await slatePage.screenshot({ path: slatePng });
  await slatePage.close();

  const clipsDir = path.join(tmpDir, 'ScreeningClips');
  fs.mkdirSync(clipsDir, { recursive: true });
  const reelMp4 = path.join(clipsDir, 'studio-reel-1080p.mp4');
  const interviewMp4 = path.join(clipsDir, 'interview-cut-02.mp4');
  const brollMp4 = path.join(clipsDir, 'broll-rooftop-4k.mp4');
  const masterWav = path.join(clipsDir, 'master-mix-24bit.wav');
  const podcastWav = path.join(clipsDir, 'podcast-master-stem.wav');
  const notesSrt = path.join(tmpDir, 'screening-notes.srt');

  execFileSync(
    'ffmpeg',
    [
      '-y', '-v', 'error',
      '-loop', '1', '-i', slatePng,
      '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=12',
      '-t', '12',
      '-r', '24',
      '-c:v', 'libx264', '-preset', 'ultrafast', '-tune', 'stillimage', '-pix_fmt', 'yuv420p',
      '-c:a', 'aac', '-b:a', '96k',
      '-movflags', '+faststart',
      reelMp4,
    ],
    { stdio: 'pipe' },
  );
  fs.copyFileSync(reelMp4, interviewMp4);
  fs.copyFileSync(reelMp4, brollMp4);

  const wavBuf = buildRichWavBuffer(14, 48000);
  fs.writeFileSync(masterWav, wavBuf);
  fs.writeFileSync(podcastWav, wavBuf);

  fs.writeFileSync(
    notesSrt,
    [
      '1',
      '00:00:00,500 --> 00:00:11,500',
      'Color grade pass 02 — optical screening locked at 24 fps.',
      '',
    ].join('\r\n'),
    'utf8',
  );

  return { clipsDir, reelMp4, interviewMp4, brollMp4, masterWav, podcastWav, notesSrt };
}

function startServer(distDir, fixtureDir) {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      let filePath;
      if (reqUrl.pathname.startsWith('/fixtures/')) {
        const base = path.basename(decodeURIComponent(reqUrl.pathname.slice('/fixtures/'.length)));
        const inClips = path.join(fixtureDir, 'ScreeningClips', base);
        filePath = fs.existsSync(inClips) ? inClips : path.join(fixtureDir, base);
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
      const ct = MIME_TYPES[ext] || 'application/octet-stream';
      if (req.method === 'HEAD') {
        res.writeHead(200, { 'Content-Type': ct, 'Content-Length': stat.size, 'Accept-Ranges': 'bytes' });
        res.end();
        return;
      }
      const range = req.headers.range;
      if (range) {
        const m = range.match(/bytes=(\d+)-(\d*)/);
        if (m) {
          const start = Number(m[1]);
          const end = m[2] ? Math.min(stat.size - 1, Number(m[2])) : stat.size - 1;
          res.writeHead(206, {
            'Content-Range': `bytes ${start}-${end}/${stat.size}`,
            'Accept-Ranges': 'bytes',
            'Content-Length': end - start + 1,
            'Content-Type': ct,
          });
          fs.createReadStream(filePath, { start, end }).pipe(res);
          return;
        }
      }
      res.writeHead(200, { 'Content-Type': ct, 'Content-Length': stat.size, 'Accept-Ranges': 'bytes' });
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => {
      resolve({ server, baseUrl: `http://127.0.0.1:${server.address().port}` });
    });
  });
}

async function main() {
  fs.mkdirSync(SCREENSHOTS_DIR, { recursive: true });
  fs.mkdirSync(ASSETS_DIR, { recursive: true });

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mediastrike-shots-'));
  const executablePath = resolveBrowserExecutable();
  const browser = await chromium.launch({
    executablePath,
    headless: true,
    args: ['--autoplay-policy=no-user-gesture-required', '--mute-audio'],
  });

  const fixtures = await generateCinemaFixtures(browser, tmpDir);
  const { server, baseUrl } = await startServer(DIST_DIR, tmpDir);

  const saveShot = async (page, filename, mirrorToAssets = true) => {
    const out1 = path.join(SCREENSHOTS_DIR, filename);
    await page.screenshot({ path: out1 });
    if (mirrorToAssets) {
      fs.copyFileSync(out1, path.join(ASSETS_DIR, filename));
    }
    console.log(`Captured ${filename}`);
  };

  try {
    const context = await browser.newContext({ viewport: { width: 1340, height: 820 }, deviceScaleFactor: 1 });
    const page = await context.newPage();

    // 1. Clean distilled Start Stage (cold launch)
    await page.goto(baseUrl, { waitUntil: 'networkidle' });
    await page.evaluate(() => localStorage.clear());
    await page.reload({ waitUntil: 'networkidle' });
    await page.waitForSelector('.ms-empty-card');
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await saveShot(page, 'mediastrike-start-stage.png', true);

    // 2. 3-Pane Dark-Studio Workspace (Folder browser + 1080p video + captions + A-B loop + bookmarks + Queue)
    await page.goto(
      `${baseUrl}/?src=${encodeURIComponent('/fixtures/studio-reel-1080p.mp4')}&src=${encodeURIComponent('/fixtures/interview-cut-02.mp4')}&src=${encodeURIComponent('/fixtures/broll-rooftop-4k.mp4')}&src=${encodeURIComponent('/fixtures/master-mix-24bit.wav')}&srt=${encodeURIComponent('/fixtures/screening-notes.srt')}`,
      { waitUntil: 'networkidle' },
    );
    await page.waitForFunction(() => {
      const v = document.querySelector('video');
      return v && v.readyState >= 2 && v.videoWidth === 1920 && v.duration > 10;
    });
    // Populate Browser folder input with real synthetic ScreeningClips directory
    const folderInput = page.locator('input[webkitdirectory]');
    await folderInput.setInputFiles(fixtures.clipsDir);
    // Open Queue too so all 3 panes are showcased cleanly
    await page.locator('.ms-topbar button:has-text("Queue")').click();

    // Pause at 5.4s, set A=2.5s, B=8.7s, add two bookmarks at 2.5s and 5.4s
    await page.evaluate(() => {
      const v = document.querySelector('video');
      if (v) {
        v.pause();
        v.currentTime = 2.5;
        v.dispatchEvent(new Event('timeupdate'));
      }
    });
    await page.keyboard.press('[');
    await page.keyboard.press('b');
    await page.evaluate(() => {
      const v = document.querySelector('video');
      if (v) {
        v.currentTime = 8.7;
        v.dispatchEvent(new Event('timeupdate'));
      }
    });
    await page.keyboard.press(']');
    await page.evaluate(() => {
      const v = document.querySelector('video');
      if (v) {
        v.currentTime = 5.4;
        v.dispatchEvent(new Event('timeupdate'));
      }
    });
    await page.keyboard.press('b');
    await page.waitForSelector('.ms-subtitle-overlay');
    await page.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : undefined));
    await page.waitForTimeout(250);
    await saveShot(page, 'mediastrike-workspace.png', true);

    // 3. Flattened Stream Inspector + Captions popover open
    await page.locator('.ms-topbar button:has-text("Inspector")').click();
    await page.waitForSelector('aside[aria-label="Stream inspector and marks"]');
    await page.locator('button.ms-captions-btn').click();
    await page.waitForSelector('.ms-popover[role="dialog"]');
    await page.waitForTimeout(150);
    await saveShot(page, 'mediastrike-inspector.png', true);
    await page.keyboard.press('Escape');
    await page.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : undefined));

    // 4. Compact minimum viewport 880x560 (proving zero stage crush & zero overflow!)
    await page.setViewportSize({ width: 880, height: 560 });
    await page.waitForTimeout(200);
    await saveShot(page, 'mediastrike-compact-880x560.png', false);
    await page.setViewportSize({ width: 1340, height: 820 });
    await page.waitForTimeout(150);

    // 5. Focus Theater View (edge-to-edge video + anchored captions + compact deck)
    await page.locator('button[aria-label="Focus theater view"]').click();
    await page.waitForTimeout(200);
    await saveShot(page, 'mediastrike-focus-view.png', true);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(150);

    // 6. Native <dialog> Keyboard Shortcuts modal
    await page.locator('button[aria-label="Keyboard shortcuts"]').click();
    await page.waitForSelector('dialog.ms-dialog[open]');
    await page.waitForTimeout(150);
    await saveShot(page, 'mediastrike-shortcuts.png', true);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(120);

    // 7. Native <dialog> About modal (flattened, zero nested card)
    await page.locator('button[aria-label="About MediaStrike"]').click();
    await page.waitForSelector('dialog.ms-dialog[open]');
    await page.waitForTimeout(150);
    await saveShot(page, 'mediastrike-about.png', false);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(120);

    // 8. Audio Screening Stage with REAL live 24-band Web Audio AnalyserNode FFT spectrum
    await page.goto(
      `${baseUrl}/?src=${encodeURIComponent('/fixtures/master-mix-24bit.wav')}&src=${encodeURIComponent('/fixtures/podcast-master-stem.wav')}&src=${encodeURIComponent('/fixtures/studio-reel-1080p.mp4')}`,
      { waitUntil: 'networkidle' },
    );
    await page.waitForSelector('.ms-audio-stage');
    await page.waitForFunction(() => {
      const v = document.querySelector('video');
      return v && v.readyState >= 2 && v.duration > 5;
    });
    if (await page.evaluate(() => document.querySelector('video')?.paused)) {
      await page.locator('.ms-play-hero').click();
    }
    await page.waitForFunction(
      () => Number(document.querySelector('.ms-spectrum-bars')?.getAttribute('data-spectrum-energy') || '0') > 5,
      { timeout: 6000 },
    );
    await page.waitForTimeout(250);
    await saveShot(page, 'mediastrike-audio-stage.png', true);
  } finally {
    await browser.close();
    server.close();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error('Screenshot capture failed:', err);
  process.exit(1);
});
