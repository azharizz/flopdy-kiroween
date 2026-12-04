// Loads the reader script from builtin.html and checks decode + layout.
const fs = require("fs"), vm = require("vm"), zlib = require("zlib"), assert = require("assert");
const html = fs.readFileSync(process.argv[2], "utf8");
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)];
assert.strictEqual(scripts.length, 1);
const sandbox = { module: { exports: {} }, atob, Blob, DecompressionStream, TextDecoder, Response };
vm.runInNewContext(scripts[0][1], sandbox);
const { decodeText, layout } = sandbox.module.exports;
const text = "Hello \uFFFC world\n\nSecond \uFFFC and \uFFFC.\n\n\u00e9 \u4e2d";
const gz = zlib.gzipSync(Buffer.from(text, "utf8")).toString("base64");
(async () => {
  assert.strictEqual(await decodeText(gz), text);
  await assert.rejects(decodeText(Buffer.from("not gzip data").toString("base64")));
  const sec = { p: [0, 1, 1], b: [0, 0, 1] };
  const pics = [{ n: 0, k: "f", t: "avif" }, { n: 1, k: "m", t: "png" }];
  const paras = layout(text, sec, pics);
  assert.strictEqual(paras.length, 3);
  assert.deepStrictEqual(JSON.parse(JSON.stringify(paras[1][3])), { n: 1, kind: "m", fmt: "png", block: true });
  assert.strictEqual(paras[0][1].fmt, "avif");
  console.log("reader js ok");
})().catch((e) => { console.error(e); process.exit(1); });
