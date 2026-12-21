/*
 * Staff Scheduler service worker (NFR-OPS-003/005): makes the app shell work offline and lets the
 * page offer "update available". It caches only the app's own static build files. Workspace data
 * lives in OPFS and never passes through here. Generated at build time by vite.config.ts.
 */
const VERSION = "__VERSION__";
const ASSETS = __ASSETS__;
const CACHE = `ss-${VERSION}`;
const SHELL = new URL("./", self.registration.scope).href;

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(ASSETS)));
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k.startsWith("ss-") && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("message", (event) => {
  if (event.data === "skipWaiting") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET" || new URL(req.url).origin !== self.location.origin) return;
  if (req.mode === "navigate") {
    // Network first so a reload picks up a new version; the cached shell when offline.
    event.respondWith(fetch(req).catch(() => caches.match(SHELL, { cacheName: CACHE })));
    return;
  }
  event.respondWith(caches.match(req, { cacheName: CACHE }).then((hit) => hit ?? fetch(req)));
});
