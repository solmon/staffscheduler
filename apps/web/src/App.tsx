import type { ReactNode } from "react";
import { Notice, ToastProvider } from "./design-system";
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

export function App() {
  return (
    <ToastProvider>
      <AppStateProvider>
        <Main />
      </AppStateProvider>
    </ToastProvider>
  );
}
