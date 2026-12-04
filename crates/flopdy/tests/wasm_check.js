// Runs reader/reader.wasm in Node (self-opening-disk task 8): decodes a Codec text stream
// and a Bitmap_Stream made by the current Rust encoder and compares with the expected bytes.
//
//   node wasm_check.js <reader.wasm> <text.fcm> <text.expected> <bits.stream> <bmps.expected>
"use strict";
const fs = require("fs");

function firstDiff(a, b) {
  if (a.length !== b.length) return "length " + a.length + " against " + b.length;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return "first difference at byte " + i;
  return null;
}

(async () => {
  const [, , wasmFile, fcm, textExp, bits, bmpExp] = process.argv;
  const { instance } = await WebAssembly.instantiate(fs.readFileSync(wasmFile));
  const X = instance.exports;
  const run = (f, b) => {
    const p = X.alloc(b.length), q = X.alloc(4);
    new Uint8Array(X.memory.buffer, p, b.length).set(b);
    const r = f(p, b.length, q), n = new DataView(X.memory.buffer).getUint32(q, true);
    X.dealloc(p, b.length); X.dealloc(q, 4);
    if (!r) throw new Error("decoder error code " + n);
    const o = new Uint8Array(X.memory.buffer, r, n).slice();
    X.dealloc(r, n);
    return o;
  };
  let bad = 0;
  const check = (what, got, want) => {
    const d = firstDiff(got, want);
    if (d) { console.error(what + ": " + d + " (reader.wasm older than the Codec? run scripts/build-reader.sh)"); bad++; }
  };
  check("decode", run(X.decode, fs.readFileSync(fcm)), fs.readFileSync(textExp));
  check("decode_bitmaps", run(X.decode_bitmaps, fs.readFileSync(bits)), fs.readFileSync(bmpExp));
  // errors come back as a null pointer and a code, never as a trap
  for (const [f, name, code, junk] of [[X.decode, "decode", 1, [1, 2, 3, 4, 5, 6, 7, 8]], [X.decode_bitmaps, "decode_bitmaps", 5, [1, 255, 255]]]) {
    try { run(f, new Uint8Array(junk)); console.error(name + " accepted garbage"); bad++; }
    catch (e) { if (!e.message.endsWith("code " + code)) { console.error(name + ": " + e.message); bad++; } }
  }
  if (bad) process.exit(1);
  console.log("wasm_check: ok");
})().catch(e => { console.error(e.stack || e); process.exit(1); });
