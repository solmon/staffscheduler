# ADR-0010: React + TypeScript + Tailwind CSS + HeroUI frontend, with Rust logic compiled to WASM

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Supersedes** | [ADR-0003](0003-tauri-desktop-shell-with-leptos-ui.md) (Leptos UI; the Tauri shell itself is kept) |
| **Specs** | [06 Workflows and UI](../../specs/06-workflows-ui.md), [NFR-USE-*](../../specs/06-workflows-ui.md#usability) |

## Context

- The product needs a modern, polished UI with light and dark mode, and later user branding.
- The React ecosystem offers far richer component, grid, chart and animation libraries than Leptos.
- Scheduling logic must stay in Rust, so it is identical on web and desktop and testable in one place.

## Decision

- **Frontend:** React, TypeScript (strict), Vite, **Tailwind CSS v4**, **HeroUI** components, Framer Motion, TanStack Table, TanStack Virtual and TanStack Router, dnd-kit, Recharts, Zustand, React Hook Form, Lucide icons.
- **The same frontend serves both distributions.** It's deployed as the static site, and Tauri 2 loads it for the desktop apps.
- **Rust ↔ TypeScript boundary:**
  - The `scheduler-wasm` crate exposes a coarse-grained API through `wasm-bindgen`.
  - TypeScript types are **generated** from Rust structs with `tsify`.
  - Heavy work runs in **Web Workers** (Comlink).
  - On desktop, heavy work may run natively instead, through Tauri commands behind the same TypeScript interface.
- **No scheduling or validation logic in TypeScript.** That includes rules, scoring, solving and Excel parsing.
- **Design-system wrapper.** Screens import components from `apps/web/src/design-system/`, never from `@heroui/*` directly.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| Leptos (Rust UI) | Single language | Small component ecosystem; harder to deliver a polished, branded UI |
| **React + HeroUI** ✅ | Polished components built on React Aria (accessible); Tailwind tokens; large ecosystem | Two languages; larger bundle |
| React + shadcn/ui | Code is copied into the repo, so no package dependency | More assembly needed for a polished look; HeroUI remains a fallback the wrapper allows |
| Dioxus | Rust and React-like | Ecosystem and API churn |

## Consequences

- **Positive:** A modern UX quickly. Strong accessibility foundations. Runtime theming through CSS variables ([ADR-0013](0013-theming-design-tokens-and-branding.md)).
- **Negative:** Two toolchains (Cargo and npm). The interface between JavaScript and WASM needs a careful design, sending snapshots plus small deltas rather than chatty calls.
- **Lock-in:** HeroUI v3 is Apache-2.0-licensed but backed by a small company. The design-system wrapper limits the cost of replacing it.
- **Follow-ups:**
  - Scaffold `apps/web` and `apps/desktop`.
  - Add the `tsify` type generation step to the build.
  - Add Storybook for component and theme review.
