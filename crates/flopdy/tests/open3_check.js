// Node check of reader/open3.html on a built 3b page (pictures design.md, "Reader").
//
//   node open3_check.js <page.html> <dir>
//
// <dir> holds text.bin (the Text_Stream) and one file per picture the page must make:
// F<n> (Figure n: BMP of a Drawing, or the joined AVIF) and P<n> (Formula bitmap n, BMP).
// The page code runs with the real Decoder_Wasm: the text, then `background` with fake image
// slots, and every picture is compared byte for byte with the file.
"use strict";
const fs = require("fs");
const path = require("path");
const assert = require("assert");
const { resolveObjectURL } = require("buffer");

const T = new TextDecoder("windows-1252");
const html = fs.readFileSync(process.argv[2], "latin1");
const dir = process.argv[3];

function load() {
  const a = html.indexOf("<script>") + 8, b = html.lastIndexOf("</script>");
  const m = { exports: {} };
  new Function("module", html.slice(a, b))(m);
  return m.exports;
}

async function bytesOf(url) {
  if (url.startsWith("data:")) return new Uint8Array(Buffer.from(url.slice(url.indexOf(",") + 1), "base64"));
  const blob = resolveObjectURL(url);
  assert(blob, "not a blob URL: " + url.slice(0, 40));
  return new Uint8Array(await blob.arrayBuffer());
}

(async () => {
  const o = load();
  void T;
  const c = o.parseContainer(o.openPayload(o.P, o.K));
  assert.strictEqual(c.mode, 2);
  const text = await o.decodeText(c);
  assert(Buffer.from(text).equals(fs.readFileSync(path.join(dir, "text.bin"))), "text differs");
  assert(o.sections(text).length > 0);

  const want = fs.readdirSync(dir).filter(f => /^[FP]\d+$/.test(f));
  const U = {}, W = {}, slots = {};
  for (const k of want) { slots[k] = { src: null }; W[k] = [slots[k]]; }
  // text came first; now the pictures arrive in the background, in small chunks
  let ticks = 0;
  const st = global.setTimeout;
  global.setTimeout = (f, t) => { ticks++; return st(f, t); };
  o.background(c, U, W);
  const t0 = Date.now();
  while (Object.keys(W).length && Date.now() - t0 < 60000) await new Promise(r => st(r, 20));
  assert.strictEqual(Object.keys(W).length, 0, "pictures never arrived: " + Object.keys(W).join(","));
  for (const k of want) {
    assert(slots[k].src, "no source for " + k);
    const got = await bytesOf(slots[k].src);
    assert(Buffer.from(got).equals(fs.readFileSync(path.join(dir, k))), "picture " + k + " differs");
  }
  console.log("open3 ok: " + want.length + " pictures, " + ticks + " timeouts");
})().catch(e => { console.error(e); process.exit(1); });
