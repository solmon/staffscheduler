---
name: add-ui-screen
description: Add or change a React screen, component, or theme token in apps/web (Tailwind + HeroUI design system, light/dark/brand theming, engine client calls). Use for any UI/UX work in the frontend.
---

# Add a UI screen or component

Standards: [typescript-react.md](../../../docs/standards/typescript-react.md), [ADR-0010](../../../docs/architecture/adr/0010-react-tailwind-heroui-frontend.md), [ADR-0013](../../../docs/architecture/adr/0013-theming-design-tokens-and-branding.md). Spec: [06 — Workflows and UI](../../../docs/specs/06-workflows-ui.md).

1. **Check the spec.** Find the workflow or screen in spec 06. If the behavior is new, use the `spec-change` skill first, and brainstorm with the user before making large changes.
2. **Data comes from the engine.** Add or extend the Rust API in `scheduler-wasm`, and the desktop command if needed, then regenerate the TypeScript types. Call it through `src/engine/`. Never compute rules, eligibility or scores in TypeScript.
3. **Components:**
   - Use the existing `src/design-system/` components.
   - If you need a HeroUI component that isn't wrapped yet, add a wrapper there. Set sensible defaults, require accessible labels, use tokens only.
   - Screens never import `@heroui/*` directly.
4. **Styling:**
   - Use semantic token classes only.
   - If you need a new color meaning (for example, a new shift tag), add a token in `src/theme/` for light, dark and the brand-pack generator. Don't use a raw color.
5. **States:** design loading (skeletons), empty (friendly illustration or copy with a primary action), error (plain-language message with a retry option) and success states.
6. **Big data:** lists or grids over about 200 rows use TanStack Virtual. Long work shows progress and can be cancelled.
7. **Accessibility:**
   - keyboard path through the screen
   - focus management in modals
   - `aria-label`s on icon buttons
   - no meaning conveyed by color alone
   - `prefers-reduced-motion` respected
8. **Stories and tests:**
   - `*.stories.tsx` rendering light, dark and the sample brand pack
   - `*.test.tsx` for behavior, with a mocked engine transport
   - a Playwright step if it's part of a core flow
9. **Verify:** `npm run lint -w apps/web`, `npm test -w apps/web`, `npm run build -w apps/web`. Check in the browser in both modes. Report anything you couldn't check visually.
