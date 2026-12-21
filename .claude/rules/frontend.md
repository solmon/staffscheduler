---
paths:
  - "apps/web/**"
---

# Frontend rules (React + TypeScript + Tailwind + HeroUI)

Full standard: @docs/standards/typescript-react.md

- **No scheduling or validation logic in TypeScript.** Call `src/engine/`, which uses Rust WASM in workers or Tauri commands. Use the generated engine types; never redefine them.
- Screens import components **only from `src/design-system/`**, never `@heroui/*` directly. Add a wrapper there if one is missing.
- Platform differences live only in `src/platform/` (`web.ts` / `tauri.ts`).
- **Tokens only:** semantic classes (`bg-background`, `text-foreground`, `bg-primary`, `bg-shift-night`, …). No hex colors and no palette classes such as `bg-blue-500`. It must look right in light, dark and a sample brand pack.
- Accessibility: React Aria/HeroUI controls, accessible names, no meaning conveyed by color alone, keyboard-navigable grid, respect `prefers-reduced-motion`.
- TypeScript strict, no `any`. Co-locate `*.test.tsx` and `*.stories.tsx`.
- Before finishing: `npm run lint -w apps/web`, `npm test -w apps/web`, `npm run build -w apps/web`.
