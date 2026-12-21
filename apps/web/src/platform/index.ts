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
