import { useCallback, useEffect, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { SwitchCard } from "../../theme/OptionCard";
import {
  PAYABLE,
  barHeights,
  costText,
  dateText,
  limitText,
  measureOf,
  megabytes,
  priceText,
  priceWhen,
  purposeName,
  remarks,
  savedText,
  serviceName,
  useText,
  withPaid,
  type AiUsePage,
  type Measure,
  type Named,
  type Totals,
} from "./aiCostModel";
import "./ai-cost.css";

/** While the page is open the figures are read again this often, and whenever the window is looked at again. */
const REFRESH_MS = 30_000;

function Line({ name, totals, sub, model }: { name: string; totals: Totals; sub?: boolean; model?: string }) {
  return (
    <div className={sub ? "ac-line ac-line--sub" : "ac-line"}>
      <span className="ac-line-name">{name}</span>
      <span className="ac-line-cost">{costText(totals)}</span>
      <span className="ac-line-use">{[model, useText(totals), savedText(totals)].filter(Boolean).join(" · ")}</span>
    </div>
  );
}

function Chart({ days }: { days: Named[] }) {
  const paid = days.some((d) => d.totals.costPico > 0);
  const [chosen, setChosen] = useState<Measure | null>(null);
  const [at, setAt] = useState<number | null>(null);
  const by: Measure = chosen ?? (paid ? "cost" : "requests");
  const heights = barHeights(days, by);
  const values = days.map((d) => measureOf(d.totals, by));
  const top = values.indexOf(Math.max(...values));
  const shown = days[at ?? top];
  const onKey = (e: KeyboardEvent) => {
    const step = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    setAt((i) => Math.min(days.length - 1, Math.max(0, (i ?? days.length - 1) + (i === null ? 0 : step))));
  };
  const readout = `${at === null ? "Highest, " : ""}${dateText(shown.name)}: ${costText(shown.totals)} · ${useText(shown.totals)}`;
  return (
    <div className="hx-card ac-card">
      <div className="ac-card-head">
        <span className="ac-card-title">Last 30 days</span>
        <div className="hx-seg" role="radiogroup" aria-label="What the bars show">
          {(["cost", "requests"] as const).map((m) => (
            <button key={m} type="button" role="radio" aria-checked={by === m} className={`hx-seg-btn ${by === m ? "hx-seg-btn--on" : ""}`} onClick={() => setChosen(m)}>
              {m === "cost" ? "Cost" : "Requests"}
            </button>
          ))}
        </div>
      </div>
      {values[top] > 0 ? (
        <>
          <div className="ac-readout">{readout}</div>
          <div className="ac-bars" role="img" tabIndex={0} aria-label={`${by === "cost" ? "Cost" : "Requests"} per day. ${readout}`} onKeyDown={onKey} onBlur={() => setAt(null)} onMouseLeave={() => setAt(null)}>
            {days.map((d, i) => (
              <div key={d.name} className={`ac-bar-slot ${at === i ? "is-at" : ""}`} onMouseEnter={() => setAt(i)}>
                <div className="ac-bar" style={{ height: `${heights[i]}%` }} />
              </div>
            ))}
          </div>
          <div className="ac-axis">
            <span>{dateText(days[0].name)}</span>
            <span>Today</span>
          </div>
        </>
      ) : (
        <div className="hx-empty">{by === "cost" ? "Nothing was paid in these 30 days." : "No requests in these 30 days."}</div>
      )}
    </div>
  );
}

function Table({ title, rows }: { title: string; rows: Named[] }) {
  const used = rows.filter((r) => r.totals.requests > 0).reverse();
  return (
    <details className="hx-card ac-card ac-details">
      <summary>{title}</summary>
      {used.length === 0 ? <div className="hx-empty">Nothing yet.</div> : used.map((r) => <Line key={r.name} name={dateText(r.name)} totals={r.totals} />)}
    </details>
  );
}

export interface AiCostPageProps {
  initialPage?: AiUsePage;
  initialError?: string;
}

/** Which AI services were used, how much, and what it costs. */
export function AiCostPage({ initialPage, initialError }: AiCostPageProps = {}) {
  const [page, setPage] = useState<AiUsePage | null>(initialPage ?? null);
  const [error, setError] = useState<string | null>(initialError ?? null);
  const [period, setPeriod] = useState<"today" | "month">("today");
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);

  const load = useCallback(async () => {
    try {
      setPage(await invoke<AiUsePage>("ai_usage_summary"));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    const look = () => {
      if (document.visibilityState === "visible") void load();
    };
    void load();
    const timer = setInterval(look, REFRESH_MS);
    window.addEventListener("focus", look);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", look);
    };
  }, [load]);

  /** Do something, then show the new figures; an error stays on screen. */
  const run = async (job: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await job();
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setConfirm(false);
    }
  };

  const banner = error && (
    <div className="hx-alerts-error" role="alert">
      <span className="hx-alerts-error-msg">{`AI use could not be read or changed: ${error}`}</span>
      <button type="button" className="hx-btn hx-btn--tiny" onClick={() => void load()}>
        Retry
      </button>
    </div>
  );
  if (!page) return <div className="hx-page">{banner || <div className="hx-note">Loading…</div>}</div>;

  const now = page[period];
  const when = period === "today" ? "today" : "this month";
  return (
    <div className="hx-page">
      {banner}
      <div className="ac-tiles" role="radiogroup" aria-label="Period">
        {(["today", "month"] as const).map((p) => (
          <button key={p} type="button" role="radio" aria-checked={period === p} className={`ac-tile ${period === p ? "is-on" : ""}`} onClick={() => setPeriod(p)}>
            <span className="ac-tile-label">{p === "today" ? "Today" : "This month"}</span>
            <span className="ac-tile-cost">{costText(page[p].totals)}</span>
            <span className="ac-tile-use">{useText(page[p].totals)}</span>
          </button>
        ))}
      </div>
      {remarks(now.totals).map((r) => (
        <div key={r} className="hx-note">
          {r}
        </div>
      ))}

      <Chart days={page.days} />

      <div className="hx-section">{`Services, ${when}`}</div>
      <div className="hx-card ac-card">
        {now.services.length === 0 && <div className="hx-empty">{`No AI service was used ${when}.`}</div>}
        {now.services.map((s) => (
          <div key={s.service} className="ac-group">
            <Line name={serviceName(s.service)} totals={s.totals} model={s.models.length === 1 && s.service !== "worker" ? s.models[0].name : undefined} />
            {s.models.length > 1 && s.models.map((m) => <Line key={m.name} name={m.name} totals={m.totals} sub />)}
          </div>
        ))}
      </div>

      {now.purposes.length > 0 && (
        <>
          <div className="hx-section">{`What for, ${when}`}</div>
          <div className="hx-card ac-card">
            {now.purposes.map((p) => (
              <Line key={p.name} name={purposeName(p.name)} totals={p.totals} />
            ))}
          </div>
        </>
      )}

      {page.limits.length > 0 && (
        <>
          <div className="hx-section">Free daily limits</div>
          <div className="hx-card ac-card">
            {page.limits.map((l) => {
              const { text, percent } = limitText(l);
              return (
                <div key={`${l.service}/${l.model}`} className={`ac-limit ${percent >= 90 ? "is-low" : ""}`}>
                  <span className="ac-line-name">{l.model}</span>
                  <span className="ac-line-cost">{percent >= 100 ? "used up" : `${percent}% used`}</span>
                  <div className="ac-meter" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent} aria-label={`${serviceName(l.service)} ${l.model}`}>
                    <div style={{ width: `${percent}%` }} />
                  </div>
                  <span className="ac-line-use">{`${text}, ${l.reported ? `as ${serviceName(l.service)} reports` : "counted by NEXUS over the last 24 hours"}`}</span>
                </div>
              );
            })}
          </div>
        </>
      )}

      <div className="hx-section">My plan</div>
      {PAYABLE.map((s) => (
        <SwitchCard
          key={s}
          title={`I pay for ${serviceName(s)}`}
          desc={
            page.paidSince[s]
              ? "Requests since you switched this on count at the full price. Switching it off counts them as free again."
              : "Off: the free plan, which costs nothing. On: requests from now on count at the full price."
          }
          checked={page.paidSince[s] !== undefined}
          disabled={busy}
          onChange={(on) => void run(() => invoke("settings_patch", { patch: { aiPaidSince: withPaid(page.paidSince, s, on, Math.floor(Date.now() / 1000)) } }))}
        />
      ))}

      <Table title="Day by day" rows={page.days} />
      <Table title="Month by month" rows={page.months} />

      <details className="hx-card ac-card ac-details">
        <summary>Prices used</summary>
        <div className="hx-note">{`Read from each provider's own page on ${dateText(page.pricesChecked)} ${page.pricesChecked.slice(0, 4)}. In US dollars, without tax.`}</div>
        {page.prices.map((p) => (
          <div key={`${p.service}/${p.model}/${p.from}/${p.overPrompt}`} className="ac-price">
            <span className="ac-line-name">{`${serviceName(p.service)}: ${p.model}`}</span>
            <span className="ac-line-use">{[priceWhen(p), priceText(p) + (p.approx ? " (approximate)" : ""), p.free && p.rates ? "free plan available" : ""].filter(Boolean).join(" · ")}</span>
            {p.note && <span className="ac-line-use">{p.note}</span>}
            <span className="ac-source">{p.source.replace("https://", "")}</span>
          </div>
        ))}
      </details>

      <div className="hx-section">Records</div>
      <div className="hx-note">
        {page.all.requests === 0
          ? "Nothing is recorded yet. Counting starts with the next request to an AI service."
          : `${useText(page.all)} since ${dateText(page.since ?? "")} ${(page.since ?? "").slice(0, 4)}. ${megabytes(page.bytes)} of at most ${megabytes(page.maxBytes)}, then the oldest are deleted.`}{" "}
        Only numbers and names of models are kept, on this computer: never what you said, an answer or a key.
      </div>
      {page.unreadable > 0 && <div className="hx-note">{`${page.unreadable} damaged ${page.unreadable === 1 ? "record was" : "records were"} skipped.`}</div>}
      {page.future > 0 && <div className="hx-note">{`${page.future} ${page.future === 1 ? "record has" : "records have"} a date after today: the clock was wrong then. They count only in the total.`}</div>}
      <div className="ac-clear">
        {confirm ? (
          <div className="hx-confirm-inline">
            <span className="hx-confirm-msg">Delete all records for good?</span>
            <button type="button" className="hx-btn hx-btn--tiny" onClick={() => setConfirm(false)}>
              Cancel
            </button>
            <button type="button" className="hx-btn hx-btn--tiny hx-btn--danger" disabled={busy} onClick={() => void run(() => invoke("ai_usage_clear"))}>
              Delete all
            </button>
          </div>
        ) : (
          <button type="button" className="hx-btn hx-btn--tiny" disabled={busy || page.bytes === 0} onClick={() => setConfirm(true)}>
            Clear records
          </button>
        )}
      </div>
    </div>
  );
}
