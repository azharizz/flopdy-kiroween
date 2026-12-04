// Node check of the "Ask the town" request builder of reader/open3.html.
//   node ask_check.js <manifest.json> <comma list of ticked chapter indexes, or "-"> <mode>
// Prints the REQUEST.TXT text the page would save (empty when nothing is ticked).
"use strict";
const fs = require("fs");
const path = require("path");
const html = fs.readFileSync(path.join(__dirname, "..", "..", "..", "reader", "open3.html"), "latin1");
const m = { exports: {} };
new Function("module", html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>")).replace("@KEY@", "0").replace("@PAYLOAD@", ""))(m);
const man = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const ticked = process.argv[3] === "-" ? [] : process.argv[3].split(",").map(Number);
process.stdout.write(m.exports.request(man, ticked, process.argv[4]));
