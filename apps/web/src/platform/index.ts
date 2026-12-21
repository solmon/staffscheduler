/**
 * The only module that knows which platform we're on (typescript-react standard). Screens and the
 * engine client ask this module; they never sniff for Tauri themselves.
 */
export type PlatformKind = "web" | "desktop";

export const platform: PlatformKind =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window ? "desktop" : "web";

/** Call a native desktop command. Only valid when `platform === "desktop"`. */
export async function invokeNative<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

/** Save bytes as a file: browser download on web, native save dialog on desktop. */
export async function saveBytes(fileName: string, data: Uint8Array | string, mime = "application/octet-stream"): Promise<boolean> {
  const bytes = typeof data === "string" ? new TextEncoder().encode(data) : data;
  if (platform === "desktop") {
    const path = await invokeNative<string | null>("save_bytes", { fileName, bytes: Array.from(bytes) });
    return path !== null;
  }
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: mime }));
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

/** Ask the user for a file and read it (works in browsers and the desktop webview). */
export function pickFile(accept: string): Promise<{ name: string; bytes: Uint8Array } | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = async () => {
      const f = input.files?.[0];
      resolve(f ? { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) } : null);
    };
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/** Random UUID for exchange file ids (Web Crypto, local only). */
export const newId = () => crypto.randomUUID();
