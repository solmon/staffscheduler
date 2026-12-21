# ADR-0013: Theming through design tokens: light/dark mode and user brand packs

| | |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-21 |
| **Deciders** | Project maintainer |
| **Specs** | [06 Theming and branding](../../specs/06-workflows-ui.md#theming-and-branding) |

## Context

The UI must support light, dark and system modes now, and user customization of look and feel and branding later. Organizations should be able to apply their own colors and logo without forking the app.

## Decision

- **All visual values are semantic design tokens:** colors (`background`, `foreground`, `primary`, `secondary`, `success`, `warning`, `danger`, plus scheduling tokens such as `shift-day`, `shift-night` and `gap`), radius, shadow, font and density.
- Tokens are CSS variables, set through the HeroUI theme plugin and Tailwind v4. Components never hard-code colors.
- **Mode:** Light, Dark or System. It's applied as a class on `<html>` and switches instantly. The choice is stored in the workspace and in local preferences.
- **Brand packs** (phase 2) are JSON files. Users import, export or edit them in Settings. A pack contains:
  - app name and logo (embedded image, no remote URLs)
  - primary and secondary colors, from which the full shade scale is generated
  - font, chosen from bundled fonts only
  - density, radius and shadow style
  - shift color palette
- **Accessibility guardrail:** generated palettes are checked for WCAG AA contrast in both modes. The app warns about failing combinations, and the user can opt into automatic adjustment.
- **Motion:** use animation to emphasize the dashboard, comparison and empty states. Respect `prefers-reduced-motion`. Keep the roster grid calm and dense.

## Alternatives considered

| Option | Pros | Cons |
|---|---|---|
| Hard-coded themes | Simple | No branding; forks needed |
| **Token-based themes + brand packs** ✅ | Runtime switching; branding without code; shareable | Every component must respect tokens (enforced through the design-system wrapper and lint rules) |

## Consequences

- **Positive:** Organizations can brand the app with a file. Dark mode comes for free with every new component.
- **Negative:** Discipline required: no raw hex colors or Tailwind palette classes in screens.
- **Follow-ups:** Define the token catalog, a JSON Schema for brand packs, and Storybook stories that render in each theme.
