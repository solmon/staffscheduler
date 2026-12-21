import { CalendarClock, ShieldCheck } from "lucide-react";
import { ThemeToggle } from "./design-system";
import { platform } from "./platform";
import { Dashboard } from "./screens/Dashboard";

export function App() {
  return (
    <div className="min-h-dvh">
      <header className="sticky top-0 z-10 border-b border-border bg-background/80 backdrop-blur">
        <div className="mx-auto flex max-w-6xl items-center gap-3 px-6 py-3">
          <div aria-hidden className="grid size-9 place-items-center rounded-xl bg-gradient-to-br from-brand-from to-brand-to text-white shadow-md">
            <CalendarClock size={18} />
          </div>
          <span className="text-lg font-semibold tracking-tight">Staff Scheduler</span>
          <span className="ml-2 hidden items-center gap-1 rounded-full bg-success-soft px-2.5 py-0.5 text-xs text-success-soft-foreground sm:inline-flex">
            <ShieldCheck aria-hidden size={12} /> Local-only · {platform === "desktop" ? "Desktop" : "Browser"}
          </span>
          <div className="ml-auto">
            <ThemeToggle />
          </div>
        </div>
      </header>
      <main>
        <Dashboard />
      </main>
    </div>
  );
}
