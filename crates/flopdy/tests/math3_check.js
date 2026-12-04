// Node check: every LaTeX line of <file> (accepted by Latex_Check wide) is drawn by the
// Math_Renderer of reader/open3.html, and the MathML is well formed.
//   node math3_check.js <file with one LaTeX string per line>
"use strict";
const fs = require("fs");
const path = require("path");
const assert = require("assert");
const html = fs.readFileSync(path.join(__dirname, "..", "..", "..", "reader", "open3.html"), "latin1");
const m = { exports: {} };
new Function("module", html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>")).replace("@KEY@", "0").replace("@PAYLOAD@", ""))(m);
function wellFormed(x) {
  const re = /<(\/?)([a-z]+)([^<>]*?)(\/?)>|([^<>]+)/g;
  const stack = [];
  let r, last = 0;
  while ((r = re.exec(x))) {
    assert.strictEqual(r.index, last, "stray < or > in " + x);
    last = re.lastIndex;
    if (r[5] !== undefined) assert(!/&(?!#x?[0-9A-Fa-f]+;|lt;|gt;|amp;)/.test(r[5]), "raw & in " + x);
    else if (r[1]) assert.strictEqual(stack.pop(), r[2], "unbalanced in " + x);
    else if (!r[4]) stack.push(r[2]);
  }
  assert.strictEqual(last, x.length);
  assert.strictEqual(stack.length, 0, "unclosed in " + x);
}
let n = 0;
for (const tex of fs.readFileSync(process.argv[2], "utf8").split("\n")) {
  if (!tex) continue;
  let out;
  try { out = m.exports.mathml(tex); } catch (e) { throw new Error("renderer refused: " + tex + " (" + e.message + ")"); }
  wellFormed(out);
  n++;
}
console.log("math3 ok: " + n + " formulas");
