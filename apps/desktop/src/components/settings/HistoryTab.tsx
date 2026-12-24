import type { HistoryPayload } from "../../ipc/events";
import { useHistory, type CopyResult } from "../../viewmodels/useHistory";

const DATE_FORMAT = new Intl.DateTimeFormat("es-MX", {
  dateStyle: "medium",
  timeStyle: "short",
});

/** Pestaña Historial (RF-09): los últimos 20 textos completos, con botón Copiar. */
export function HistoryTab() {
  const { entries, failed, copyResult, copy } = useHistory();

  return (
    <>
      <p className="settings-note">
        Se guardan los últimos 20 textos en este equipo. El audio nunca se
        guarda
      </p>
      {failed && (
        <p className="settings-error" role="alert">
          No se pudo leer el historial
        </p>
      )}
      {entries?.length === 0 && (
        <p className="settings-empty">Todavía no hay dictados</p>
      )}
      <ul className="settings-list">
        {entries?.map((entry) => (
          <HistoryItem
            key={entry.createdAt}
            entry={entry}
            result={
              copyResult?.createdAt === entry.createdAt ? copyResult : null
            }
            onCopy={copy}
          />
        ))}
      </ul>
    </>
  );
}

interface HistoryItemProps {
  entry: HistoryPayload;
  /** Resultado de copiar esta entrada, si fue la última que se copió. */
  result: CopyResult | null;
  onCopy: (entry: HistoryPayload) => void;
}

function HistoryItem({ entry, result, onCopy }: HistoryItemProps) {
  const date = new Date(entry.createdAt);
  const dateId = `history-${String(entry.createdAt)}`;

  return (
    <li className="settings-card">
      <div className="history-header">
        <time id={dateId} dateTime={date.toISOString()}>
          {DATE_FORMAT.format(date)}
        </time>
        {result?.ok === false && (
          <span className="settings-error" role="alert">
            No se pudo copiar
          </span>
        )}
        <button
          type="button"
          className="settings-button"
          aria-describedby={dateId}
          onClick={() => {
            onCopy(entry);
          }}
        >
          {result?.ok ? "Copiado" : "Copiar"}
        </button>
      </div>
      <p className="history-text">{entry.text}</p>
    </li>
  );
}
