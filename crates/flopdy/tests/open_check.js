// Node checks of reader/open.html (self-opening-disk task 7, also run on built pages).
//
//   node open_check.js template <cp1252.json>        template-level checks
//   node open_check.js page <page.html> <container.bin> <text-stream.bin> [<bmp-table.bin>]
//
// The page code is evaluated the way a browser reads it: the page bytes are
// decoded as windows-1252, the script text is cut out and run with `module`
// defined, so the functions are exported and the boot code does not run.
"use strict";
const fs = require("fs");
const path = require("path");
const assert = require("assert");

const root = path.join(__dirname, "..", "..", "..");

function load(html, key, payload) {
  const a = html.indexOf("<script>") + 8, b = html.lastIndexOf("</script>");
  let src = html.slice(a, b);
  if (key !== undefined) src = src.replace("@KEY@", key).replace("@PAYLOAD@", payload);
  const m = { exports: {} };
  new Function("module", src)(m);
  return m.exports;
}

function wellFormed(x) {
  const re = /<(\/?)([a-z]+)([^<>]*?)(\/?)>|([^<>]+)/g;
  const stack = [];
  let m, last = 0;
  while ((m = re.exec(x))) {
    assert.strictEqual(m.index, last, "stray < or > in " + x);
    last = re.lastIndex;
    if (m[5] !== undefined) {
      assert(!/&(?!#x?[0-9A-Fa-f]+;|lt;|gt;|amp;)/.test(m[5]), "raw & in text: " + x);
    } else if (m[1]) {
      assert.strictEqual(stack.pop(), m[2], "unbalanced </" + m[2] + "> in " + x);
    } else if (!m[4]) {
      stack.push(m[2]);
    }
  }
  assert.strictEqual(last, x.length, "stray text in " + x);
  assert.strictEqual(stack.length, 0, "unclosed tags in " + x);
}

async function template(cpFile) {
  const html = fs.readFileSync(path.join(root, "reader", "open.html"), "latin1");
  const o = load(html, "0", "");

  // cp1252: Rust table equals the browser's TextDecoder for all 256 bytes
  const rust = JSON.parse(fs.readFileSync(cpFile, "utf8"));
  const T = new TextDecoder("windows-1252");
  let P = "";
  for (let b = 0; b < 256; b++) {
    const ch = T.decode(new Uint8Array([b]));
    assert.strictEqual(ch.codePointAt(0), rust[b], "cp1252 differs at byte " + b);
    P += ch;
  }
  // the page maps characters back to bytes, then XORs the key
  const got = o.openPayload(P, 0x5a);
  for (let b = 0; b < 256; b++) assert.strictEqual(got[b], b ^ 0x5a);
  assert.throws(() => o.openPayload("a\u0100b", 0), /character 1/);

  // Math_Renderer against the Latex_Check verdicts (the same files as the Rust tests)
  const lines = [];
  for (const f of ["crates/flopdy/tests/fixtures/latex_cases.tsv"]) {
    for (const l of fs.readFileSync(path.join(root, f), "utf8").split("\n")) {
      if (!l) continue;
      const k = l.indexOf("\t");
      lines.push([l.slice(0, k) === "ok", l.slice(k + 1)]);
    }
  }
  // the cache lines the narrow Latex_Check accepts (argument 2), else the whole cache
  const cacheLines = process.argv[4]
    ? fs.readFileSync(process.argv[4], "utf8").split("\n").filter(Boolean)
    : fs.readFileSync(path.join(root, "formulas", "gr10-maths.tsv"), "utf8").split("\n").filter(Boolean).map(l => l.slice(l.indexOf("\t") + 1));
  for (const l of cacheLines) lines.push([true, l]);
  let n = 0;
  for (const [ok, tex] of lines) {
    let out = null, err = null;
    try { out = o.mathml(tex); } catch (e) { err = e; }
    assert.strictEqual(err === null, ok, (ok ? "should render: " : "should be rejected: ") + tex + (err ? " (" + err.message + ")" : ""));
    if (out !== null) { wellFormed(out); n++; }
  }
  assert.strictEqual(o.mathml("a", true), '<math display="block"><mi>a</mi></math>');
  assert(/<mtable>/.test(o.mathml("a & b \\\\ c & d")));
  assert.strictEqual(o.mathml("\\text{a<b}"), "<math><mtext>a&#60;b</mtext></math>");
  assert.throws(() => o.mathml("\\constructor"), /outside the subset/);

  // Text_Stream: sections and reference tokens
  const stream = new TextEncoder().encode("One\x01a \uFFFCF0; b \uFFFCx\\pi\x03\n\nnext\0Two\x01plain");
  const s = o.sections(stream);
  assert.deepStrictEqual(s.map(x => x.title), ["One", "Two"]);
  assert.deepStrictEqual(o.refs(s[0].body), [["a ", { k: "F", n: 0 }, " b ", { k: "x", x: "\\pi" }], ["next"]]);
  assert.deepStrictEqual(o.sections(new Uint8Array(0)), []);
  console.log("open_check template: ok (" + n + " formulas rendered, " + lines.length + " verdicts)");
}

async function page(htmlFile, containerFile, textFile, bmpsFile) {
  const html = new TextDecoder("windows-1252").decode(fs.readFileSync(htmlFile));
  const o = load(html);
  const bytes = o.openPayload(o.P, o.K);
  assert.deepStrictEqual(Buffer.from(bytes), fs.readFileSync(containerFile));
  const c = o.parseContainer(bytes);
  const text = await o.decodeText(c);
  assert.deepStrictEqual(Buffer.from(text), fs.readFileSync(textFile));
  const secs = o.sections(text);
  for (const s of secs) {
    for (const para of o.refs(s.body)) {
      for (const r of para) {
        if (r.k === "F") assert(c.figs[r.n], "figure " + r.n + " missing");
        if (r.k === "m" || r.k === "M") assert(r.n < (c.mode ? 1e9 : c.pngs.length), "formula picture " + r.n + " missing");
      }
    }
  }
  if (c.mode) {
    // Codec pages: the Decoder_Wasm, run by the page code, must give the expected BMP table
    const pics = await o.formulaPics(c), t = fs.readFileSync(bmpsFile), n = t.readUInt32LE(0);
    assert.strictEqual(pics.length, n);
    for (let i = 0; i < n; i++) assert.deepStrictEqual(Buffer.from(pics[i]), t.subarray(t.readUInt32LE(4 + 4 * i), t.readUInt32LE(8 + 4 * i)));
  }
  console.log("open_check page: ok (" + secs.length + " sections, mode " + c.mode + ")");
}

const [, , mode, ...args] = process.argv;
(mode === "template" ? template(...args) : mode === "page" ? page(...args) : Promise.reject(new Error("usage: open_check.js template|page ...")))
  .catch(e => { console.error(e.stack || e); process.exit(1); });
