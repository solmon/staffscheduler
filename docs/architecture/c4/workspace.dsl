/*
 * Staff Scheduler — C4 model (Structurizr DSL). Single source of truth for architecture diagrams.
 * Render/validate: see docs/architecture/README.md#diagrams.
 *
 * Tags: "Future" = not in v1 (dashed/grey). "External" = third-party hosting/tools.
 */
workspace "Staff Scheduler" "Free, open-source, local-first workforce scheduling (web + desktop)." {

    !identifiers hierarchical

    model {
        user = person "Scheduler / Manager" "Loads data and rules, generates and compares candidates, edits, publishes, records call-outs."
        peer = person "Peer Scheduler" "Uses their own workspace; exchanges lending/commitment files."
        staff = person "Staff Member" "Receives exported rosters and .ics files. Does not use the tool."

        statichost = softwareSystem "Static Web Host" "Serves the web app's static files (GitHub Pages by default). Never receives user data." "External"
        releases = softwareSystem "GitHub Releases" "Hosts signed desktop installers and the updater manifest." "External"
        hr = softwareSystem "HR / EHR Systems" "Possible future data sources (e.g. FHIR R4)." "Future"

        ss = softwareSystem "Staff Scheduler" "Generates, scores, repairs and exports department schedules on the user's device." {

            web = container "Web Frontend" "Screens, design system, theming, state; same bundle for browser and desktop." "React, TypeScript, Tailwind CSS, HeroUI" "Browser" {
                screens = component "Screens" "Start, data, skills & roles, rules, schedule grid, compare, call-outs, exchange, settings." "React"
                designSystem = component "Design System" "Wrappers over HeroUI; the only place screens get components from." "React, HeroUI"
                theme = component "Theme Engine" "Design tokens, light/dark/system, brand packs, contrast checks." "Tailwind CSS v4, CSS variables"
                engineClient = component "Engine Client" "Typed API (generated TS types); worker or Tauri transport." "TypeScript, Comlink"
                platform = component "Platform Adapter" "Web: downloads, file picker. Desktop: Tauri invoke (dialogs run in Rust)." "TypeScript"
                webStore = component "Web Workspace Store" "Workspace repository in a worker; same SQL migrations and row shapes as scheduler-store (ADR-0015)." "TypeScript, @sqlite.org/sqlite-wasm, OPFS SAH pool"
                serviceWorker = component "Service Worker" "Precaches the app's static build for offline use; offers updates. Never sees workspace data." "JavaScript (generated at build)"
            }

            workers = container "Engine Workers" "Rust engine compiled to WASM; one worker per candidate solve." "Rust → WebAssembly, Web Workers" "Worker" {
                wasmApi = component "WASM API" "wasm-bindgen entry points; snapshot + delta protocol." "scheduler-wasm"
                core = component "Domain Model" "Entities, role + skill eligibility, invariants, time." "scheduler-core"
                rules = component "Rules Catalog & Checkers" "Typed rules, inheritance, strictness, contradiction checks, independent checkers." "scheduler-rules"
                scoring = component "Scoring Engine" "Scorecard, incremental move scoring, dominance, diffs." "scheduler-scoring"
                engine = component "Scheduling Engine" "Problem index, solver registry, heuristic backend, profiles, diversity, repair." "scheduler-engine"
                io = component "Import / Export" "Excel/CSV (calamine, rust_xlsxwriter), .ics, exchange files." "scheduler-io"
            }

            desktop = container "Desktop Backend" "Tauri host: native commands, file dialogs, native engine (incl. CP-SAT), workspace files, updater." "Rust, Tauri 2" "Desktop" {
                commands = component "Command API" "Allow-listed Tauri commands mirroring the engine client API." "apps/desktop"
                nativeEngine = component "Native Engine" "Same Rust crates compiled natively; threads; CP-SAT adapter." "scheduler-engine (feature cpsat)"
                store = component "Workspace Store" "SQLite repositories, migrations, SQLCipher option." "scheduler-store, rusqlite"
            }

            workspaceDb = container "Workspace File" "All data, rules, runs, candidates, schedules, history, theme." "SQLite (.ssched); OPFS on web, file on desktop" "Database"
            files = container "User Files" "Excel workbooks, roster exports, .ics, exchange files, brand/rule packs, workspace downloads." "Local file system" "File"
        }

        # Context
        user -> ss "Builds and publishes schedules with"
        peer -> files "Sends/receives exchange files"
        files -> staff "Rosters and .ics shared with (by user)"
        user -> statichost "Loads web app from" "HTTPS"
        user -> releases "Downloads desktop app from" "HTTPS"
        ss -> releases "Checks for updates (desktop, optional)" "HTTPS"
        ss -> hr "Imports from (future)" "" "Future"

        # Containers
        user -> ss.web "Uses"
        statichost -> ss.web "Serves static files of"
        ss.web -> ss.workers "Runs engine jobs in" "postMessage (Comlink)"
        ss.web -> ss.desktop "Invokes native commands (desktop only)" "Tauri IPC"
        ss.web -> ss.workspaceDb "Reads/writes (web)" "SQLite-WASM over OPFS"
        ss.desktop -> ss.workspaceDb "Reads/writes (desktop)" "rusqlite / SQLCipher"
        ss.web -> ss.files "Uploads/downloads (web)" "File System Access / download"
        ss.desktop -> ss.files "Opens/saves via native dialogs"

        # Frontend components
        user -> ss.web.screens "Interacts with"
        ss.web.screens -> ss.web.designSystem "Renders with"
        ss.web.designSystem -> ss.web.theme "Styled by tokens from"
        ss.web.screens -> ss.web.engineClient "Generate, score, edit, import/export"
        ss.web.screens -> ss.web.platform "Open/save workspace, files"
        ss.web.engineClient -> ss.workers.wasmApi "Calls (web, and desktop fallback)" "Comlink"
        ss.web.engineClient -> ss.desktop.commands "Calls (desktop native path)" "Tauri invoke"
        ss.web.screens -> ss.web.webStore "Loads/saves departments, schedules, audit (web)" "Comlink"
        ss.web.webStore -> ss.workspaceDb "Persists (web)" "SQLite-WASM/OPFS"
        statichost -> ss.web.serviceWorker "Delivers app files cached by" "HTTPS"
        ss.web.platform -> ss.desktop.commands "File + workspace ops (desktop)" "Tauri invoke"

        # Engine components
        ss.workers.wasmApi -> ss.workers.engine "Runs generation/repair"
        ss.workers.wasmApi -> ss.workers.scoring "Scores schedules/edits"
        ss.workers.wasmApi -> ss.workers.io "Parses/writes Excel"
        ss.workers.engine -> ss.workers.rules "Encodes rules; verifies with checkers"
        ss.workers.engine -> ss.workers.scoring "Evaluates moves with"
        ss.workers.engine -> ss.workers.core "Uses"
        ss.workers.scoring -> ss.workers.rules "Uses checkers"
        ss.workers.rules -> ss.workers.core "Uses"
        ss.workers.io -> ss.workers.rules "Validates rule params"
        ss.workers.io -> ss.workers.core "Uses"

        # Desktop components
        ss.desktop.commands -> ss.desktop.nativeEngine "Runs generation/repair/scoring"
        ss.desktop.commands -> ss.desktop.store "Opens/saves workspace"
        ss.desktop.store -> ss.workspaceDb "SQL"

        deploymentEnvironment "Web" {
            deploymentNode "Static host" "GitHub Pages (default) or any static host" "CDN" {
                softwareSystemInstance statichost
            }
            deploymentNode "User device" "" "Windows / Linux / macOS" {
                deploymentNode "Browser" "" "Chrome, Edge, Firefox, Safari" {
                    containerInstance ss.web
                    containerInstance ss.workers
                    deploymentNode "Origin Private File System" "" "OPFS" {
                        containerInstance ss.workspaceDb
                    }
                }
                deploymentNode "File system" "" "" {
                    containerInstance ss.files
                }
            }
        }

        deploymentEnvironment "Desktop" {
            deploymentNode "GitHub" "" "Releases" {
                softwareSystemInstance releases
            }
            deploymentNode "User device" "" "Windows 10/11 x64 or Linux x64" {
                deploymentNode "Staff Scheduler app" "MSI/NSIS (Windows), AppImage/.deb (Linux)" "Tauri 2" {
                    deploymentNode "System WebView" "" "WebView2 / WebKitGTK" {
                        containerInstance ss.web
                        containerInstance ss.workers
                    }
                    containerInstance ss.desktop
                }
                deploymentNode "File system" "" "" {
                    containerInstance ss.workspaceDb
                    containerInstance ss.files
                }
            }
        }
    }

    views {
        systemContext ss "SystemContext" "Local-first: user devices only; hosts serve static files and installers." {
            include *
            include peer staff
            autolayout lr
        }

        container ss "Containers" "Inside the app (web and desktop share the frontend and engine)." {
            include *
            autolayout lr
        }

        component ss.workers "EngineComponents" "Rust crates shared by the WASM workers and the native desktop engine." {
            include *
            autolayout tb
        }

        component ss.web "FrontendComponents" "React frontend structure." {
            include *
            autolayout lr
        }

        dynamic ss.web "GenerateCandidates" "Generate N candidates in parallel and compare them." {
            user -> ss.web.screens "Choose horizon, profiles, solver; Generate"
            ss.web.screens -> ss.web.engineClient "generate(run_request)"
            ss.web.engineClient -> ss.workers "One job per profile (parallel workers)"
            ss.web.engineClient -> ss.desktop "Or native solve with CP-SAT (desktop)"
            ss.web.screens -> ss.web.platform "Save run + candidates to workspace"
            autolayout lr
        }

        deployment ss "Web" "WebDeployment" "Browser deployment: static files in, nothing out." {
            include *
            autolayout lr
        }

        deployment ss "Desktop" "DesktopDeployment" "Tauri desktop deployment for Windows and Linux." {
            include *
            autolayout lr
        }

        styles {
            element "Element" {
                color #ffffff
            }
            element "Person" {
                shape person
                background #08427b
            }
            element "Software System" {
                background #1168bd
            }
            element "External" {
                background #6b7785
            }
            element "Future" {
                background #c5cbd3
                color #3e4c59
                border dashed
            }
            element "Container" {
                background #438dd5
            }
            element "Component" {
                background #85bbf0
                color #000000
            }
            element "Database" {
                shape cylinder
            }
            element "Browser" {
                shape webbrowser
            }
            element "Worker" {
                shape hexagon
            }
            element "Desktop" {
                shape window
            }
            element "File" {
                shape folder
            }
            relationship "Future" {
                dashed true
                color #9aa5b1
            }
        }
    }
}
