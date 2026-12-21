// Fails when the gzip size of everything the web app downloads on first load exceeds the budget
// (NFR-OPS-007). Usage: node scripts/size-budget.mjs <dist-dir> <max-bytes>
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

const [dir, max] = [process.argv[2], Number(process.argv[3])];
if (!dir || !max) throw new Error("usage: size-budget.mjs <dist-dir> <max-bytes>");
// The legacy OPFS proxy ships with sqlite-wasm but is never loaded (we use the SAH pool VFS).
const skip = (f) => f.includes("opfs-async-proxy") || f.endsWith(".map") || f === "icon-512.png";
const files = [];
const walk = (d) => {
  for (const f of readdirSync(d)) {
    const p = join(d, f);
    if (statSync(p).isDirectory()) walk(p);
    else if (!skip(f)) files.push(p);
  }
};
walk(dir);
let total = 0;
for (const f of files.sort()) {
  const gz = gzipSync(readFileSync(f), { level: 9 }).length;
  total += gz;
  console.log(`${(gz / 1024).toFixed(1).padStart(9)} KiB  ${f}`);
}
console.log(`${(total / 1024 / 1024).toFixed(2)} MiB gzip total, budget ${(max / 1024 / 1024).toFixed(2)} MiB`);
if (total > max) {
  console.error("Over the download budget.");
  process.exit(1);
}
