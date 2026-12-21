# TypeScript and React Standard

Applies to `apps/web` (and the TypeScript in `apps/desktop`, if any). Decision: [ADR-0010](../architecture/adr/0010-react-tailwind-heroui-frontend.md), [ADR-0013](../architecture/adr/0013-theming-design-tokens-and-branding.md).

## Boundaries

- **No scheduling or validation logic in TypeScript.** Rules, eligibility, scoring, solving and Excel parsing are Rust (`scheduler-wasm`). The UI calls the engine client and renders results.
- **Generated types only.** Engine types come from the generated `scheduler-wasm` package (`tsify`). Never redefine them by hand. If a type is missing, add it in Rust.
- **Screens import UI components only from `src/design-system/`**, never `@heroui/*` directly. The wrapper is where defaults, accessibility labels and token usage are enforced, and it limits lock-in.
- **Platform differences stay in `src/platform/`** (`web.ts`, `tauri.ts`). Screens never check "are we in Tauri?".
- **Heavy work goes through `src/engine/`** (workers or Tauri commands). Never block the main thread for more than 50 ms.

## Language and tooling

- TypeScript `strict: true`, `noUncheckedIndexedAccess: true`. No `any`. Use `unknown` plus narrowing.
- Function components and hooks only. Name files after the component (`RosterGrid.tsx`). Co-locate tests (`RosterGrid.test.tsx`) and stories (`RosterGrid.stories.tsx`).
- State: Zustand stores per feature for app state. Local `useState` for UI-only state. No global mutable singletons.
- Forms: React Hook Form. Validation messages come from engine results, not duplicated schemas.
- Lint and format: ESLint (typescript-eslint, react-hooks, jsx-a11y) and Prettier, or Biome. Must be clean in CI.
- Dependencies: permissive licenses only. Pin versions through `package-lock.json`. Justify new dependencies in the PR.

## Styling and theming

- **Tokens only.** Use semantic Tailwind classes backed by theme tokens (`bg-background`, `text-foreground`, `bg-primary`, `text-danger`, `bg-shift-night`, …). **No raw hex colors and no Tailwind palette classes** (`bg-blue-500`) in screens or components.
- Every component must look right in **light, dark, and a sample brand pack**. Check it in Storybook.
- Motion: use HeroUI and Framer Motion defaults. Respect `prefers-reduced-motion`. Keep the roster grid free of decorative animation.
- Density: support `compact` and `comfortable` through tokens, not one-off padding.

## Accessibility (WCAG 2.1 AA)

- Use HeroUI/React Aria components for interactive controls. Don't build custom ones from `div`s.
- Every interactive element has an accessible name. Icon-only buttons need `aria-label`.
- Never convey meaning by color alone. Breaches, gaps and shift types also use icons or text.
- The roster grid is keyboard navigable: arrow keys, Enter to edit, Escape to cancel.

## Privacy

- No analytics, trackers, remote fonts, CDNs or external images. Everything is bundled.
- Never `console.log` employee data. Use IDs in debug output.
- `localStorage` holds only preferences, such as theme and recent workspace names, never workforce data.
