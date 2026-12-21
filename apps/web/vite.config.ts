/// <reference types="node" />
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

/**
 * Emits `sw.js` with a precache list of every build output plus the public files (NFR-OPS-003).
 * The cache name changes whenever any file changes, which drives the "update available" prompt.
 */
function serviceWorker(): Plugin {
  const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
  return {
    name: "staffscheduler-service-worker",
    apply: "build",
    generateBundle(_options, bundle) {
      const built = Object.keys(bundle).filter((f) => !f.endsWith(".map"));
      const pub = readdirSync(here("./public"));
      const files = [...new Set([...built, ...pub])].filter((f) => f !== "sw.js").sort();
      const hash = createHash("sha256");
      for (const f of built.sort()) {
        const out = bundle[f]!;
        hash.update(f).update(out.type === "chunk" ? out.code : out.source);
      }
      for (const f of pub.sort()) hash.update(f).update(readFileSync(here(`./public/${f}`)));
      const source = readFileSync(here("./sw-template.js"), "utf8")
        .replace("__VERSION__", hash.digest("hex").slice(0, 16))
        .replace("__ASSETS__", JSON.stringify(["./", ...files.map((f) => `./${f}`)]));
      this.emitFile({ type: "asset", fileName: "sw.js", source });
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), serviceWorker()],
  // Relative base so the same build works on GitHub Pages sub-paths and inside Tauri.
  base: "./",
  worker: { format: "es" },
  // sqlite-wasm locates its .wasm and OPFS proxy relative to its own module; pre-bundling breaks that.
  optimizeDeps: { exclude: ["@sqlite.org/sqlite-wasm"] },
  server: { port: 5173, strictPort: true },
  build: { target: "es2022" },
});
