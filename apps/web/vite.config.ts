import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Relative base so the same build works on GitHub Pages sub-paths and inside Tauri.
  base: "./",
  worker: { format: "es" },
  // sqlite-wasm locates its .wasm and OPFS proxy relative to its own module; pre-bundling breaks that.
  optimizeDeps: { exclude: ["@sqlite.org/sqlite-wasm"] },
  server: { port: 5173, strictPort: true },
  build: { target: "es2022" },
});
