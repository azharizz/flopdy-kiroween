// One headless Chrome check of the website flow (post-office task 5):
// tick a chapter, make the floppy, open OPEN.HTM, look at the reader, open "Ask the town".
//
//   node scripts/website-check.js <base url, e.g. http://127.0.0.1:8099/> [<chapter index in the Maths book>]
//
// Needs Google Chrome in /Applications and `flopdy serve` running on the base url.
// Talks to Chrome through the DevTools protocol (Node's own WebSocket and fetch).
"use strict";
const { spawn } = require("child_process");
const path = require("path");
const assert = require("assert");

const base = process.argv[2] || "http://127.0.0.1:8099/";
const chapter = Number(process.argv[3] || 0);
const chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const port = 9333;
const sleep = ms => new Promise(r => setTimeout(r, ms));

async function main() {
  const proc = spawn(chrome, [
    "--headless=new", "--no-sandbox", "--disable-gpu", "--no-first-run", `--remote-debugging-port=${port}`,
    `--user-data-dir=${path.join(__dirname, "..", "target", "tmp", "chrome-flow")}`, "about:blank",
  ], { stdio: "ignore" });
  try {
    let list;
    for (let i = 0; i < 50 && !list; i++) {
      try { list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json(); } catch { await sleep(200); }
    }
    assert(list, "Chrome did not start");
    const ws = new WebSocket(list.find(t => t.type === "page").webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
    let id = 0;
    const waiting = new Map();
    ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id && waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } };
    const send = (method, params = {}) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
    const js = async expr => {
      const r = await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true });
      if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception || r.result.exceptionDetails));
      return r.result.result.value;
    };
    const until = async (expr, what, ms = 180000) => {
      const t0 = Date.now();
      while (Date.now() - t0 < ms) { if (await js(expr).catch(() => false)) return; await sleep(300); }
      throw new Error("timed out waiting for " + what);
    };
    await send("Page.enable");
    await send("Page.navigate", { url: base });
    await until(`document.querySelectorAll("#tree > details").length >= 4`, "the book list");
    const books = await js(`document.querySelectorAll("#tree > details").length`);
    // tick one chapter of the Maths book (the last book)
    const ticked = await js(`(() => {
      const b = document.querySelectorAll("#tree > details")[${books - 1}];
      const c = b.querySelectorAll(":scope > details > summary input")[${chapter}];
      c.click();
      return c.parentElement.textContent.trim();
    })()`);
    assert(/Sections? picked/.test(await js(`document.querySelector("#pickinfo").textContent`)), "pick summary");
    // nothing ticked is refused in words
    await js(`document.querySelector("#none").click()`);
    await js(`document.querySelector("#makeit").click()`);
    assert(/Nothing is ticked/.test(await js(`document.querySelector("#msg").textContent`)), "nothing ticked message");
    await js(`(() => { document.querySelectorAll("#tree > details")[${books - 1}].querySelectorAll(":scope > details > summary input")[${chapter}].click(); })()`);
    await js(`document.querySelector("#makeit").click()`);
    await until(`!document.querySelector("#result").hidden`, "the floppy");
    const result = await js(`document.querySelector("#result").innerText`);
    const href = await js(`document.querySelector("#result a.primary").href`);
    assert(/KB used of 1,424/.test(result), result);
    // open the reply the way a teacher would
    await send("Page.navigate", { url: href });
    await until(`document.querySelectorAll("nav button").length >= 2`, "the reply page");
    const nav = await js(`[...document.querySelectorAll("nav button")].map(b => b.textContent)`);
    assert.strictEqual(nav[0], "Ask the town");
    assert(!nav.includes("@manifest"), "the Manifest is hidden");
    const first = await js(`document.querySelector("main").innerText.slice(0, 200)`);
    assert(/Reply/.test(first), "the reply letter is first: " + first);
    // Ask the town: nothing ticked saves nothing and says so
    await js(`document.querySelector("nav button.ask").click()`);
    await until(`document.querySelectorAll("main input[type=checkbox]").length > 0`, "the chapter list");
    const boxes = await js(`document.querySelectorAll("main input[type=checkbox]").length`);
    const hasSend = await js(`[...document.querySelectorAll("main button")].some(b => /Send now/.test(b.textContent))`);
    await js(`[...document.querySelectorAll("main button")].find(b => /Save REQUEST/.test(b.textContent)).click()`);
    await until(`/Nothing is ticked/.test(document.querySelector("main [role=status]").textContent)`, "the nothing-ticked answer", 5000);
    assert(hasSend, "Send now is shown over http");
    console.log(JSON.stringify({ ticked, result: result.replace(/\s+/g, " ").slice(0, 300), reply: href, nav: nav.slice(0, 4), chapterBoxes: boxes, sendNow: hasSend }, null, 1));
    ws.close();
  } finally {
    proc.kill();
  }
}
main().then(() => process.exit(0), e => { console.error(e); process.exit(1); });
