// Builds the README art and the trailer GIFs.
// usage: node generate-readme-assets.mjs <path-to-flopdy-trailer.mp4>
// needs: playwright-core (PLAYWRIGHT env or a global install), Chrome, ffmpeg
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright-core');
const HERE = path.dirname(new URL(import.meta.url).pathname);
const SHOTS = path.join(HERE, '..', 'screenshots');
const trailer = process.argv[2];
const ff = (...a) => execFileSync('ffmpeg', ['-v', 'error', '-y', ...a]);
const gif = (input, out, extra = []) => ff(...extra, '-i', input, '-filter_complex',
  'fps=10,scale=640:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff:max_colors=96[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle', out);

const browser = await chromium.launch({ channel: 'chrome' });
const art = pathToFileURL(path.join(HERE, 'src', 'readme-art.html')).href;

// banner: one still
let page = await browser.newPage({ viewport: { width: 1600, height: 560 }, deviceScaleFactor: 1 });
await page.goto(art + '#banner'); await page.evaluate(() => window.ready);
await page.screenshot({ path: path.join(HERE, 'flopdy-banner.png') });

// round trip: 8 s loop at 12 fps
page = await browser.newPage({ viewport: { width: 1280, height: 560 } });
await page.goto(art + '#loop'); await page.evaluate(() => window.ready);
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'flopdy-art-'));
for (let f = 0; f < 96; f++) {
  await page.evaluate(t => window.draw(t), f / 12);
  await page.screenshot({ path: path.join(tmp, `f${String(f).padStart(3, '0')}.png`) });
}
await browser.close();
ff('-framerate', '12', '-i', path.join(tmp, 'f%03d.png'), '-filter_complex',
  'scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=none', path.join(HERE, 'flopdy-round-trip.gif'));

if (!trailer) { console.log('no trailer given: skipped film GIFs'); process.exit(0); }
// film excerpts: [name, start s, length s]
const FILM = [
  ['film-hook', 0.4, 10.6], ['film-pick', 29.2, 7.5], ['film-trip', 45.4, 9], ['film-open', 64.3, 9.2],
  ['film-read', 76.7, 8.2], ['film-fill', 105.9, 10], ['film-race', 116.3, 7], ['film-ai', 123.7, 10],
  ['film-science', 141.5, 8.2], ['film-kiro', 150.1, 9.6], ['film-history', 160.1, 8.6], ['film-logo', 169.6, 8.2],
];
for (const [name, ss, t] of FILM) gif(trailer, path.join(HERE, name + '.gif'), ['-ss', String(ss), '-t', String(t)]);
// stills for the tables: [name, time s]
const STILL = [['hook-books', 7.0], ['pick', 33], ['trip', 50], ['back', 59], ['open-htm', 71], ['read', 80], ['ask-town', 88], ['offline', 100],
  ['fill', 113], ['ai-formula', 131], ['science', 146], ['kiro', 157], ['history', 166], ['close', 175]];
for (const [name, at] of STILL) ff('-ss', String(at), '-i', trailer, '-frames:v', '1', '-vf', 'scale=960:-1', '-q:v', '3', path.join(SHOTS, name + '.jpg'));
console.log('done');
