import { platform } from "../platform";
import { desktopHost } from "./desktop";
import type { WorkspaceHost } from "./types";
import { webHost } from "./web";

export type * from "./types";

let host: WorkspaceHost | undefined;

export function workspaceHost(): WorkspaceHost {
  host ??= platform === "desktop" ? desktopHost() : webHost();
  return host;
}

export function setWorkspaceHost(h: WorkspaceHost | undefined) {
  host = h;
}
