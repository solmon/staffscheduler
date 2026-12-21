// Apply the saved theme before first paint to avoid a light flash in dark mode. Mirrors src/theme/mode.ts.
try {
  var m = localStorage.getItem("ss-theme-mode") || "system";
  var dark = m === "dark" || (m === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  var a = localStorage.getItem("ss-accent");
  if (a && a !== "default" && /^[a-z]+$/.test(a)) document.documentElement.dataset.accent = a;
} catch (e) {}
