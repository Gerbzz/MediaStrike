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
const SCREENSHOTS_DIR = path.join(REPO_ROOT, 'assets', 'screenshots');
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

function startServer(distDir) {
  return new Promise((resolve) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');
      const rel = reqUrl.pathname === '/' ? 'index.html' : reqUrl.pathname.replace(/^\/+/, '');
      const filePath = path.join(distDir, rel);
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
      res.writeHead(200, { 'Content-Type': ct, 'Content-Length': stat.size, 'Accept-Ranges': 'bytes' });
      fs.createReadStream(filePath).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => {
      resolve({ server, baseUrl: `http://127.0.0.1:${server.address().port}` });
    });
  });
}

// Original, deterministic landscape artwork for the silent media fixtures. Chromium
// encodes each scene once, then ffmpeg creates seekable clips in a temporary folder.
function drawLandscape({ seed, palette, moon, water, tower }) {
  let state = seed;
  const random = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296;
  const canvas = document.createElement('canvas');
  const w = canvas.width = 1920;
  const h = canvas.height = 1080;
  const c = canvas.getContext('2d');
  const [sky, haze, disc, far, near, trees, ink] = palette.split(' ').map((value) => '#' + value);
  function gradient(top, bottom, ...colors) {
    const fill = c.createLinearGradient(0, top, 0, bottom);
    colors.forEach((color, i) => fill.addColorStop(i / (colors.length - 1), color));
    return fill;
  }
  function polygon(color, pts) {
    c.beginPath();
    for (const [x, y] of pts) c.lineTo(x, y);
    c.closePath();
    c.fillStyle = color;
    c.fill();
  }
  function circle(color, x, y, r) {
    c.beginPath();
    c.arc(x, y, r, 0, Math.PI * 2);
    c.fillStyle = color;
    c.fill();
  }
  function ridge(points, amplitude) {
    const outline = [];
    function part([x, y], [x2, y2], a) {
      if (x2 - x < 2) { outline.push([x, y]); return; }
      const p = [(x + x2) / 2, (y + y2) / 2 + (random() - 0.5) * a];
      part([x, y], p, a * 0.59);
      part(p, [x2, y2], a * 0.59);
    }
    for (let i = 1; i < points.length; i++) part(points[i - 1], points[i], amplitude);
    return outline;
  }
  function pine(x, y, size, color) {
    c.fillStyle = color;
    c.fillRect(x - size * .011, y - size, size * .022, size * 1.04);
    for (let side = -1; side <= 1; side += 2) {
      const pts = [[x, y - size]];
      for (let t = .03; t < .95; t += .02 + random() * .04) {
        const dx = side * (.03 + t * .16) * size * (.5 + random() * .5);
        const top = y + size * (t - 1);
        pts.push([x + dx * .18, top], [x + dx, top + size * .07], [x + dx * .7, top + size * .066]);
      }
      pts.push([x, y - size * .1]);
      polygon(color, pts);
    }
  }
  const sx = tower ? 1170 : 310 + random() * 1300;
  const sy = moon ? 237 : 380;
  c.fillStyle = gradient(0, 630, sky, haze, disc);
  c.fillRect(0, 0, w, h);
  const glow = c.createRadialGradient(sx, sy, 40, sx, sy, 590);
  glow.addColorStop(0, disc + '99');
  glow.addColorStop(1, disc + '00');
  circle(glow, sx, sy, 590);
  if (moon) {
    for (let i = 0; i < 1100; i++) circle(disc, random() * w, random() * 450, random() * 1.4);
  }
  circle(disc, sx, sy, moon ? 72 : 144);
  for (let i = 0; i < 52; i++) {
    const x = random() * w, y = 75 + random() * 380, size = 30 + 450 * random();
    c.globalAlpha = random() * .23;
    polygon(i % 4 ? disc : far, ridge([[x - size, y], [x, y - size * .045], [x + size, y + 3]], size * .055));
  }
  c.globalAlpha = 1;
  for (let layer = 0; layer < 5; layer++) {
    const baseline = 442 + layer * 65;
    const points = Array.from({ length: 14 }, (_, i) => {
      const x = i * 150;
      const valley = 1 - Math.min(1, Math.abs(x - sx) / 800);
      return [x, baseline + valley * 113 - random() * (175 - 18 * layer)];
    });
    const line = ridge(points, 76 - layer * 6);
    const fill = gradient(baseline - 124, baseline + 134, [far, far, near, near, trees][layer], layer > 2 ? near : haze);
    polygon(fill, [...line, [w, h], [0, h]]);
    if (layer > 2) {
      for (const [x, y] of line) {
        if (random() > .65) pine(x, y + 3, (layer - 2) * (random() * 21 + 3), fill);
      }
    }
  }
  if (water) {
    c.fillStyle = gradient(738, h, haze, near, trees);
    c.fillRect(0, 738, w, h - 738);
    for (let i = 0; i < 5000; i++) {
      const x = random() * w, y = 738 + random() * 342;
      c.globalAlpha = random() * .56;
      c.fillStyle = Math.abs(x - sx) < random() * (y - 400) / 2 ? disc : i % 2 ? near : haze;
      c.fillRect(x, y, 2 + random() * 76, random() * 3);
    }
    c.globalAlpha = 1;
  }
  const hill = ridge([[0, 568], [284, 651], [530, 635], [770, 820], [1130, water ? 1095 : 955], [1610, 913], [w, 634]], 105);
  polygon(gradient(610, h, trees, ink), [...hill, [w, h], [0, h]]);
  for (const [x, y] of hill) {
    if (random() > .8 && (!tower || x < 300 || x > 640)) {
      pine(x, y + 8, 24 + (1 - Math.sin(x / w * Math.PI)) * random() * 250, trees);
    }
  }
  if (tower) {
    c.translate(486, 440);
    c.strokeStyle = ink;
    for (const side of [-1, 1]) {
      polygon(ink, [[side * 41, 40], [side * 50, 40], [side * 64, 270], [side * 53, 270]]);
      for (let i = 0; i < 2; i++) {
        c.beginPath(); c.moveTo(side * (45 + i * 5), i * 89 + 53); c.lineTo(-side * (50 + i * 5), i * 89 + 142);
        c.lineWidth = 5; c.stroke();
      }
    }
    c.fillStyle = ink;
    c.fillRect(-75, 40, 150, 11); c.fillRect(-54, -20, 108, 62);
    polygon(ink, [[-71, -19], [0, -46], [71, -19]]);
    c.fillRect(-74, 18, 148, 3);
    for (let x = -72; x < 75; x += 18) c.fillRect(x, 18, 3, 24);
    c.fillRect(24, -108, 3, 85); c.fillRect(18, -88, 18, 2);
    c.fillStyle = disc;
    for (let x = -47; x < 52; x += 20) c.fillRect(x, -13, 16, 26);
    c.resetTransform();
  }
  if (!moon) {
    for (let i = 0; i < 10; i++) {
      const x = 738 + random() * 300, y = 230 + random() * 130, d = 4 + random() * 13;
      c.strokeStyle = trees; c.lineWidth = 2.5; c.beginPath(); c.moveTo(x - d, y - d * .5);
      c.quadraticCurveTo(x - 3, y - 3, x, y + 3);
      c.quadraticCurveTo(x + 4, y - 4, x + d, y - d * .3); c.stroke();
    }
  }
  for (let i = 0; i < 120; i++) {
    const x = random() * w;
    pine(x, h + 28, (Math.abs(x - 1000) / 1000) ** 4 * (100 + random() * 645) + random() * 88, ink);
  }
  const pixels = c.getImageData(0, 0, w, h);
  for (let i = 0; i < pixels.data.length; i += 4) {
    const grain = (random() - .5) * 10;
    for (let j = 0; j < 3; j++) pixels.data[i + j] += grain;
  }
  c.putImageData(pixels, 0, 0);
  return canvas.toDataURL('image/png').split(',')[1];
}

const scenes = [
  ['The Last Lookout', 314, 'c25149 ffa350 fff4b2 d06042 923642 421e33 170f20', false, true, true],
  ['Hushed Valleys', 160, '38717c b8d4bb fff3c3 83b5a9 447579 193e44 0a2428', false, false],
  ['A Quiet Orbit', 243, '14132d 5355a7 d8eefb 514d99 302a6e 151538 090c20', true, true],
  ['Distant Shores', 487, '3b5786 f59081 ffe6be ba6a7e 6b4570 2e244a 16162a', false, true],
  ['After the Rain', 197, '567b54 b6c17c fffbe3 8f9a6f 476956 193530 101b19', false, false],
  ['Night Crossing', 215, '031742 126389 efffff 205583 112f57 071937 040b1c', true, false],
  ['Beyond the Ridge', 389, 'aa3c26 f78232 ffe987 d45222 8c311a 511f19 27111a', false, false],
  ['Northern Light', 142, '063333 179c91 d4ffec 158381 125f71 103345 041c2c', true, true],
  ['Summer Embers', 281, 'bd444c f28b81 ffe5b4 e85b63 a14057 522947 231729', false, true],
  ['First Snow', 138, '828caa c6d4d5 fdfbf5 8c94a1 50586d 253445 10131e', false, false],
];

async function generateClips(browser, directory) {
  const renderer = await browser.newPage();
  try {
    for (const [i, [title, seconds, palette, moon, water, tower]] of scenes.entries()) {
      const image = await renderer.evaluate(drawLandscape, { seed: 94 + i, palette, moon, water, tower });
      const file = path.join(directory, title + '.mp4');
      execFileSync('ffmpeg', [
        '-v', 'error', '-f', 'image2pipe', '-i', 'pipe:0', '-vf', 'loop=loop=-1:size=1:start=0,setpts=N/TB',
        '-frames:v', String(seconds), '-r', '1', '-preset', 'veryfast', '-crf', '16', '-threads', '3',
        '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', file,
      ], { input: Buffer.from(image, 'base64'), windowsHide: true });
    }
  } finally {
    await renderer.close();
  }
}

async function main() {
  fs.mkdirSync(SCREENSHOTS_DIR, { recursive: true });
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mediastrike-shots-'));
  const directory = path.join(tmpDir, 'Field Films');
  fs.mkdirSync(directory);
  const browser = await chromium.launch({
    executablePath: resolveBrowserExecutable(), headless: true,
    args: ['--autoplay-policy=no-user-gesture-required', '--mute-audio'],
  });
  const { server, baseUrl } = await startServer(DIST_DIR);
  try {
    await generateClips(browser, directory);
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (msg) => { if (msg.type() === 'error') errors.push(msg.text()); });
    const button = (name) => page.getByRole('button', { name, exact: true });
    async function capture(state) {
      const output = path.join(SCREENSHOTS_DIR, 'mediastrike-' + state + '.png');
      await page.mouse.move(0, 0);
      await page.evaluate(async () => {
        await document.fonts.ready;
        await Promise.all(document.getAnimations().map((a) => a.finished.catch(() => {})));
      });
      if (errors.length) throw new Error(errors.join('\n'));
      await page.screenshot({ path: output, animations: 'disabled' });
      if (state === 'player-dark') fs.copyFileSync(output, path.join(ASSETS_DIR, 'mediastrike-workspace.png'));
      console.log('Captured', output);
    }
    const pauseAt = async (index, seconds) => {
      await page.waitForFunction((name) => {
        const v = document.querySelector('video');
        return document.title.startsWith(name) && v?.readyState >= 2 && v.videoWidth === 1920;
      }, scenes[index][0]);
      await page.evaluate((time) => {
        const v = document.querySelector('video');
        v.pause();
        v.currentTime = time;
      }, seconds);
      await page.waitForFunction((time) => {
        const v = document.querySelector('video');
        return !v.seeking && v.readyState >= 2 && Math.abs(v.currentTime - time) < 0.1;
      }, seconds);
    };
    await page.goto(baseUrl, { waitUntil: 'networkidle' });
    await page.locator('input[webkitdirectory]').setInputFiles(directory);
    await page.waitForFunction((count) => document.querySelectorAll('.ms-grid img').length === count, scenes.length);
    for (const [index, seconds] of [[7, 60], [3, 110], [2, 190], [1, 97], [0, 132]]) {
      await page.locator('.ms-grid').getByRole('button', { name: 'Play ' + scenes[index][0] + '.mp4' }).click();
      await pauseAt(index, seconds);
      await button('Media library').click();
    }
    await page.waitForFunction(() => document.querySelectorAll('.ms-shelf progress').length === 5);
    await capture('library-dark');
    await button('Now playing').click();
    await button('Toggle playlist').click();
    await button('Clear session queue').click();
    await button('Clear queue').click();
    await page.locator('input[type="file"]:not([webkitdirectory])').first()
      .setInputFiles(scenes.slice(0, 8).map(([name]) => path.join(directory, name + '.mp4')));
    await pauseAt(0, 132);
    await page.waitForFunction(() => document.querySelectorAll('.ms-queue-row img').length === 8);
    await capture('player-dark');
    await button('Switch to light theme').click();
    await capture('player-light');
    await button('Switch to dark theme').click();
    await button('Close playlist').click();
    await button('Audio EQ & video effects').click();
    await page.getByLabel('Equalizer preset').selectOption('Cinema');
    await capture('eq-dark');
    await button('Focus theater view').click();
    await page.waitForSelector('.ms-transport-focus');
    await capture('focus-dark');
  } finally {
    await browser.close();
    server.close();
    if (path.dirname(tmpDir) === path.resolve(os.tmpdir()) && path.basename(tmpDir).startsWith('mediastrike-shots-')) {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  }
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
