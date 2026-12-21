import { useEffect, useState } from "react";
import { History } from "lucide-react";
import { Button, EmptyState, PageHeader, SearchField, Spinner } from "../design-system";
import type { AuditEntry } from "../storage/types";
import { fmtDateTime } from "../app/format";
import { useApp } from "../app/state";

const PAGE = 500;

/** Local audit log (FR-AUD-001): who changed what is not tracked — this is a single-user tool — but what and when is. */
export function AuditScreen() {
  const app = useApp();
  const [rows, setRows] = useState<AuditEntry[] | null>(null);
  const [limit, setLimit] = useState(PAGE);
  const [q, setQ] = useState("");

  useEffect(() => { void app.store.auditLog(limit).then(setRows); }, [app.store, limit]);

  if (!rows) return <Spinner label="Loading audit log" />;
  const query = q.trim().toLowerCase();
  const shown = query ? rows.filter((r) => r.action.toLowerCase().includes(query) || (r.department ?? "").toLowerCase().includes(query)) : rows;

  return (
    <div>
      <PageHeader title="Audit log" subtitle="Every save, import, export, publish and exchange in this workspace. Stored only in the workspace file." />
      {rows.length === 0 ? <EmptyState icon={<History size={28} aria-hidden />} title="Nothing recorded yet" body="Changes you make will appear here." /> : (
        <>
          <div className="mb-3 max-w-sm"><SearchField label="Filter by action or department" value={q} onChange={setQ} /></div>
          <div className="overflow-auto rounded-2xl border border-border bg-surface">
            <table className="w-full text-sm">
              <caption className="sr-only">Audit entries, newest first</caption>
              <thead className="bg-surface-secondary text-left text-muted"><tr><th scope="col" className="px-4 py-2 font-medium">When</th><th scope="col" className="px-4 py-2 font-medium">Department</th><th scope="col" className="px-4 py-2 font-medium">Action</th><th scope="col" className="px-4 py-2 font-medium">Details</th></tr></thead>
              <tbody className="divide-y divide-separator">
                {shown.map((r) => (
                  <tr key={r.id}>
                    <td className="whitespace-nowrap px-4 py-2">{fmtDateTime(r.at)}</td>
                    <td className="px-4 py-2">{r.department ?? "—"}</td>
                    <td className="px-4 py-2 font-mono text-xs">{r.action}</td>
                    <td className="max-w-md truncate px-4 py-2 font-mono text-xs text-muted" title={JSON.stringify(r.detail)}>{Object.keys(r.detail).length ? JSON.stringify(r.detail) : ""}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {rows.length >= limit && <div className="mt-3"><Button variant="secondary" onPress={() => setLimit(limit + PAGE)}>Show older entries</Button></div>}
        </>
      )}
    </div>
  );
}
