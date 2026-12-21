import { useEffect, useState, type ReactNode } from "react";
import { Button, Notice, ToastProvider } from "./design-system";
import { registerServiceWorker } from "./platform/sw";
import { AppStateProvider, useApp, type Screen } from "./app/state";
import { Shell } from "./app/Shell";
import { StartScreen } from "./screens/StartScreen";
import { DashboardScreen } from "./screens/DashboardScreen";
import { ScheduleScreen } from "./screens/schedule/ScheduleScreen";
import { CompareScreen } from "./screens/CompareScreen";
import { EmployeesScreen } from "./screens/EmployeesScreen";
import { DemandScreen } from "./screens/DemandScreen";
import { SkillsScreen } from "./screens/SkillsScreen";
import { RulesScreen } from "./screens/RulesScreen";
import { ImportExportScreen } from "./screens/ImportExportScreen";
import { ExchangeScreen } from "./screens/ExchangeScreen";
import { AuditScreen } from "./screens/AuditScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

const SCREENS: Record<Screen, () => ReactNode> = {
  dashboard: DashboardScreen,
  schedule: ScheduleScreen,
  compare: CompareScreen,
  employees: EmployeesScreen,
  demand: DemandScreen,
  skills: SkillsScreen,
  rules: RulesScreen,
  io: ImportExportScreen,
  exchange: ExchangeScreen,
  audit: AuditScreen,
  settings: SettingsScreen,
};

function Main() {
  const app = useApp();
  if (!app.workspace) return <StartScreen />;
  const View = SCREENS[app.screen] ?? DashboardScreen;
  return (
    <Shell>
      {app.error && <div className="mb-4"><Notice tone="danger" title="Something went wrong">{app.error}</Notice></div>}
      <View />
    </Shell>
  );
}

/** "Update available" prompt from the service worker (NFR-OPS-005, web only). */
function UpdatePrompt() {
  const [apply, setApply] = useState<(() => void) | null>(null);
  useEffect(() => registerServiceWorker((f) => setApply(() => f)), []);
  if (!apply) return null;
  return (
    <div className="fixed bottom-4 left-4 z-50 w-80 max-w-[calc(100%-2rem)] shadow-lg">
      <Notice tone="info" title="Update available" action={<><Button size="sm" variant="ghost" onPress={() => setApply(null)}>Later</Button><Button size="sm" onPress={apply}>Reload</Button></>}>
        A new version has been downloaded. Your work is saved; reload to use it.
      </Notice>
    </div>
  );
}

export function App() {
  return (
    <ToastProvider>
      <AppStateProvider>
        <Main />
      </AppStateProvider>
      <UpdatePrompt />
    </ToastProvider>
  );
}
