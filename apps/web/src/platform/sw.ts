import { platform } from "./index";

/**
 * Registers the offline service worker on the web build only (never in Tauri or dev). Calls
 * `onUpdate` with an `apply` function when a new version has been downloaded and is waiting.
 */
export function registerServiceWorker(onUpdate: (apply: () => void) => void): void {
  if (platform !== "web" || !import.meta.env.PROD || !("serviceWorker" in navigator)) return;
  let requested = false;
  navigator.serviceWorker.addEventListener("controllerchange", () => {
    // Only reload when the user asked for the update, not on the first install's clients.claim().
    if (requested) location.reload();
  });
  const offer = (worker: ServiceWorker) => onUpdate(() => { requested = true; worker.postMessage("skipWaiting"); });
  void navigator.serviceWorker.register("./sw.js").then((reg) => {
    if (reg.waiting && navigator.serviceWorker.controller) offer(reg.waiting);
    reg.addEventListener("updatefound", () => {
      const w = reg.installing;
      w?.addEventListener("statechange", () => {
        if (w.state === "installed" && navigator.serviceWorker.controller) offer(w);
      });
    });
  }).catch(() => undefined); // offline support is optional; the app works without it
}
