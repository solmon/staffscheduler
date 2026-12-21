import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Relative base so the same build works on GitHub Pages sub-paths and inside Tauri.
  base: "./",
  worker: { format: "es" },
  server: { port: 5173, strictPort: true },
  build: { target: "es2022" },
});
