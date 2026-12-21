# 06 — Workflows and UI

| | |
|---|---|
| **Status** | Draft v0.2 — React + HeroUI, theming |
| **Depends on** | [01](01-domain-model.md)–[05](05-import-export-exchange.md) |

## Summary

The tool is a modern React app (Tailwind CSS + HeroUI) with light and dark mode, running the same way in the browser and on desktop. It supports seven core workflows: **set up**, **import**, **configure rules**, **generate and compare**, **edit and publish**, **call-out**, and **lend or borrow staff**. The UI puts the scorecard and the explanations next to every decision.

## Roles

v1 is single-user. There are no logins and no enforced roles ([00](00-overview.md#users)). The *Scheduler* and *Manager* steps below describe activities, not permissions.

- **FR-WF-001 (Withdrawn):** OS-account-based roles. Withdrawn in v0.2 because the tool no longer runs as a managed installation.
- **FR-WF-002 (Withdrawn):** Enforced Accept permission.
- **FR-WF-003 (C):** An optional "require confirmation to publish" setting asks for a second confirmation with a comment, recorded in the change history.

## Workflows

### 0. Start

The start screen shows recent workspaces, **New**, **Open file** and **Open sample workspace** (synthetic data, so new users can explore immediately) ([FR-WS-002](05-import-export-exchange.md#workspace-files-and-backup)).

### 1. Set up a department

1. Create the department: code, time zone, period length and anchor, weekend definition, holiday calendar.
2. Define shift templates and jobs, or import them ([05](05-import-export-exchange.md)).
3. Import the organization rule pack, if one exists.
4. Set the scorecard weights and default profiles. Defaults are suggested by department type.

### 2. Import or maintain data

Import an Excel workbook, review the preview of changes, then commit ([05](05-import-export-exchange.md#import-process)). Users can also make manual changes on the entity screens. Each list has search, filtering, and bulk edit.

### 3. Configure rules

- Rule list grouped by category. Each rule shows its scope, source (local or rule pack), severity, and parameters.
- An **effective rules** view for each employee ([FR-RUL-003](02-rules-catalog.md#resolution-and-inheritance)).
- Contradiction warnings appear as rules are edited.

### 4. Generate and compare

1. Open or create the schedule period.
2. Choose the planning horizon (for example, next month or next 2 months), the profiles (default set preselected), the **solver** (Auto or a specific eligible backend, [FR-GEN-072](03-scheduling-engine.md#solver-backends)), and the time budget. Then **Generate**.
3. Watch progress, and cancel if needed ([FR-GEN-031](03-scheduling-engine.md#time-limits-progress-reproducibility)).
4. **Compare screen:** scorecards side by side, dominance flags, the difference view, a per-employee breakdown, and reasons for unfilled slots.
5. **Accept** one candidate. It becomes the Draft. The others are archived with the run.

### 5. Edit and publish

1. **Schedule grid:** rows are employees (grouped by role, level or skill), columns are days. Cells show shift and job chips with effort. An **open-gaps** lane shows unfilled slots.
2. Drag and drop or use menus to edit. Live checking: hard breaches are blocked with an explanation, soft breaches are flagged, and the scorecard updates within 200 ms ([04](04-scorecard.md#performance)).
3. Lock or unlock assignments. **Fill remaining** re-solves the unlocked parts.
4. **Publish** (Manager): creates version 1 and the outputs ([05](05-import-export-exchange.md#published-outputs-for-staff)).

### Call-out

```mermaid
flowchart TD
    A[Scheduler opens employee or shift] --> B[Record call-out:<br/>range + category]
    B --> C[Affected assignments<br/>highlighted as gaps]
    C --> D[Repair run<br/>levels 1→3]
    D --> E[2–3 options with scorecards,<br/>stability, people affected]
    E --> F{Decision}
    F -->|Accept option| G[New published version]
    F -->|Leave unfilled| H[Gap stays open + comment]
    G --> I[Change list + regenerated outputs]
    H --> I
    I --> J[Audit log]
```

- **FR-WF-010 (M):** A call-out takes **three or fewer interactions** from the schedule grid: select the employee or shift, record the call-out, then see the repair options.
- **FR-WF-011 (M):** Repair options SHALL show who is affected and how, for example "Riley Placeholder: added Night 01-12 (overtime +4 h)."

### 6. Lend or borrow staff

- **Lend:** select an employee, set the window, `max_hours` and allowed shifts, then export a **lending file** to share with the borrowing department.
- **Borrow:** import the lending file. The person appears with a *Borrowed* badge and their limits. After publishing, export a **commitment file** for the home department.
- **Receive commitments:** import the file. The commitments become blocked time. Conflicts are listed for the user to resolve ([FR-XCH-002](05-import-export-exchange.md#exchange-files)).

### 7. Close a period

The Manager closes the period after it ends. It becomes read-only and feeds fairness history.

## Main screens

| Screen | Purpose |
|---|---|
| Home / dashboard | Periods by state, pending call-outs, imports awaiting review, data warnings (expiring credentials, skill reviews due, contradictions, backup reminder) |
| Employees | List and detail, including effective rules, leave, availability, preferences, loans, and history metrics |
| Demand | Shift templates and jobs, plus a weekly demand preview |
| Rules | Catalog, rule editor, effective rules |
| Schedule | Grid editor, open gaps, live scorecard sidebar |
| Compare | Candidates or repair options side by side, with the difference view |
| Exchange | Lend, borrow, commitments, rule packs, and file history |
| Imports and exports | Templates, import history, output generation |
| Audit | Searchable change log |
| Skills & roles | Job roles, job titles (default skills), skill catalog with levels, credentials |
| Settings | Department settings, profiles, scorecard weights, solver defaults, **appearance (theme, brand pack)**, workspace encryption, backup |

## Theming and branding

Decision: [ADR-0013](../architecture/adr/0013-theming-design-tokens-and-branding.md).

- **FR-UI-001 (M):** **Light, Dark and System** modes, switchable at any time without reloading. The choice persists.
- **FR-UI-002 (M):** All colors, radius, shadows, fonts and density come from **semantic design tokens**, including scheduling tokens (`shift-day`, `shift-night`, `shift-weekend`, `gap`, `breach-hard`, `breach-soft`). Every screen and chart respects them in both modes.
- **FR-UI-003 (S):** Accent color presets in v1.
- **FR-UI-004 (S, phase 2):** **Brand packs**: import, export and edit app name, logo, primary and secondary colors (full shade scales generated automatically), font (bundled set), density (compact or comfortable), radius and shadow style, and the shift color palette. Stored in the workspace. Shareable as a JSON file.
- **FR-UI-005 (M, with FR-UI-004):** Brand colors SHALL be checked for WCAG AA contrast in light and dark modes, with warnings and an optional automatic adjustment.
- **FR-UI-006 (M):** Exported rosters (Excel/PDF) use the brand pack's name, logo and shift colors when one is set.
- **FR-UI-007 (M):** Motion (transitions, micro-interactions) SHALL respect `prefers-reduced-motion`. Expressive styling is concentrated on the dashboard, comparison and empty states. The roster grid stays dense and calm.

## Usability

- **NFR-USE-001 (M):** WCAG 2.1 AA (Web Content Accessibility Guidelines): keyboard-operable grid, sufficient contrast, and no information conveyed by color alone (for example, breach icons appear alongside colors).
- **NFR-USE-002 (S):** Undo and redo for draft edits within a session.
- **NFR-USE-003 (M):** All times are shown in the department's time zone, with clear labels for shifts that cross midnight.

## Training and change management

Choosing between scored candidates is new for most schedulers. A rollout SHALL include:

- A one-page **metric guide** (what each scorecard metric means and what "good" looks like), also available in the app as help.
- **Recommended default weights and profiles** by department type, so schedulers start from sensible settings.
- A **pilot** with 1–2 departments, running in parallel with current scheduling for at least one period before switching over.
- A short **call-out drill** in training, because the repair workflow is the most time-sensitive.
