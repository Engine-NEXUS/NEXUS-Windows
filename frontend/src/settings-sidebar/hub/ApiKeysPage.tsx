import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ApiKeyIcon } from "../ApiKeyIcons";
import { SpeechEngineStatus, useSpeechStatus } from "../SpeechEngineStatus";
import { AUTO, hasOwnAddress, missing, thinkingLine, type ThinkerList, type ThinkerService } from "./thinkerModel";

type Test = { ok: boolean; text: string } | "testing";
type Tab = "all" | ThinkerService["group"];
const TABS: [Tab, string][] = [["all", "All"], ["free", "Free"], ["paid", "Paid"], ["open", "Open models"], ["own", "Your own"]];

/** Keys for AI services, and which of them does the thinking. The list comes from src-tauri/src/thinker.rs. */
export function ApiKeysPage({ onChanged }: { onChanged: () => void }) {
  const [list, setList] = useState<ThinkerList | null>(null);
  const [tab, setTab] = useState<Tab>("all");
  const [open, setOpen] = useState<string | null>(null);
  const [draft, setDraft] = useState({ key: "", model: "", base: "" });
  const [models, setModels] = useState<string[]>([]);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const [tests, setTests] = useState<Record<string, Test>>({});
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [speech, refreshSpeech] = useSpeechStatus();

  const load = useCallback(async () => {
    try {
      setList(await invoke<ThinkerList>("thinker_list"));
    } catch (e) {
      setError(String(e));
    }
  }, []);
  useEffect(() => void load(), [load]);

  /** Run one change; what Rust refused is shown, and the page always shows what is really saved. */
  const change = async (work: () => Promise<unknown>) => {
    setError(null);
    setBusy(true);
    try {
      await work();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      await load();
      setBusy(false);
      onChanged();
      refreshSpeech();
    }
  };

  const choose = (service: string) => change(() => invoke("thinker_set", { service, active: true }));

  const setUp = (s: ThinkerService) => {
    setOpen(open === s.id ? null : s.id);
    setDraft({ key: "", model: s.model, base: s.baseUrl });
    setModels([]);
    setError(null);
    if (s.hasKey || !s.needsKey) invoke<string[]>("thinker_models", { service: s.id }).then(setModels).catch(() => {});
  };

  const save = async (s: ThinkerService) => {
    const saved = await change(async () => {
      // the address first: the key is checked at that address
      await invoke("thinker_set", { service: s.id, model: draft.model, baseUrl: hasOwnAddress(s) ? draft.base : null, active: false });
      // an empty key field means "unchanged"
      if (draft.key.trim()) await invoke("api_key_set", { service: s.id, key: draft.key.trim() });
    });
    if (saved) {
      setOpen(null);
      setDraft({ key: "", model: "", base: "" });
      setTests((t) => ({ ...t, [s.id]: undefined as never }));
    }
  };

  const test = async (s: ThinkerService) => {
    setTests((t) => ({ ...t, [s.id]: "testing" }));
    let result: Test;
    try {
      result = await invoke<{ ok: boolean; text: string }>("thinker_test", { service: s.id });
    } catch (e) {
      result = { ok: false, text: String(e) };
    }
    setTests((t) => ({ ...t, [s.id]: result }));
    refreshSpeech();
  };

  if (!list) return <div className="hx-page">{error && <div className="hx-error" role="alert">{error}</div>}</div>;

  const gemini = list.services.find((s) => s.id === "gemini");
  const chosen = list.services.find((s) => s.id === list.active);

  return (
    <div className="hx-page">
      <div className="hx-card hx-connection-choice">
        <div className="hx-choice-body">
          <div className="hx-choice-icon-wrap">
            <ApiKeyIcon service={chosen?.id ?? "groq"} size={36} />
          </div>
          <div className="hx-choice-meta">
            <div className="hx-choice-title">Thinking: {chosen?.label ?? "NEXUS chooses"}</div>
            <div className="hx-choice-sub" role="status">{thinkingLine(list)}</div>
          </div>
        </div>
        <div className="hx-choice-selector-row">
          <label className="hx-choice-label" htmlFor="thinker-choice">Who answers questions and decides</label>
          <select id="thinker-choice" className="hx-choice-select" value={list.active} disabled={busy} onChange={(e) => void choose(e.target.value)}>
            <option value={AUTO}>NEXUS chooses (the free services)</option>
            {list.services.map((s) => (
              <option key={s.id} value={s.id}>{s.label}{s.ready ? "" : ` (${missing(s).toLowerCase()})`}</option>
            ))}
          </select>
        </div>
        <div className="hx-choice-sub">
          <strong>Hearing</strong> stays with Groq, or with this computer when Groq cannot.
        </div>
        <div className="hx-choice-sub">
          <strong>Seeing</strong> the screen and pictures stays with Gemini{gemini?.hasKey ? "." : ", which has no key yet."}
        </div>
        <SpeechEngineStatus status={speech} />
      </div>

      {error && !open && <div className="hx-error" role="alert">{error}</div>}

      <div className="hx-category-tabs">
        {TABS.map(([id, label]) => (
          <button key={id} type="button" className={`hx-cat-btn ${tab === id ? "is-active" : ""}`} onClick={() => setTab(id)} aria-pressed={tab === id}>
            {label}
          </button>
        ))}
      </div>

      <div className="hx-catalog-list">
        {list.services.filter((s) => tab === "all" || s.group === tab).map((s) => {
          const active = s.id === list.active;
          const result = tests[s.id];
          return (
            <div className={`hx-card hx-key-card ${active ? "is-active-brain" : ""}`} key={s.id}>
              <div className="hx-key-head">
                <div className="hx-key-brand">
                  <div className="hx-key-logo-wrap" title={s.label}><ApiKeyIcon service={s.id} size={32} /></div>
                  <div className="hx-key-info">
                    <div className="hx-key-title">{s.label}{active && <span className="hx-brain-badge">Thinking</span>}</div>
                    <div className="hx-key-sub">{s.hint}</div>
                  </div>
                </div>
                <span className={`hx-pill ${s.ready ? "hx-pill--on" : ""}`}>{missing(s) || "Ready"}</span>
              </div>

              {s.hasKey && <div className="hx-key-mask">{s.masked}</div>}

              <div className="hx-card-footer">
                {!active && s.ready && (
                  <button type="button" className="hx-btn hx-btn--tiny hx-btn--accent" disabled={busy} onClick={() => void choose(s.id)}>
                    Use for thinking
                  </button>
                )}
                {s.ready && (
                  <button type="button" className="hx-btn hx-btn--tiny" disabled={result === "testing"} title="Asks one very short question" onClick={() => void test(s)}>
                    {result === "testing" ? "Testing…" : "Test"}
                  </button>
                )}
                <div className="hx-actions-right">
                  {confirmDelete === s.id ? (
                    <>
                      <button type="button" className="hx-btn hx-btn--tiny" onClick={() => setConfirmDelete(null)}>Keep</button>
                      <button
                        type="button"
                        className="hx-btn hx-btn--tiny hx-btn--danger"
                        disabled={busy}
                        onClick={() => void change(() => invoke("api_key_delete", { service: s.id })).then(() => setConfirmDelete(null))}
                      >
                        Delete key
                      </button>
                    </>
                  ) : (
                    <>
                      {s.hasKey && (
                        <button type="button" className="hx-btn hx-btn--tiny hx-btn--danger-ghost" onClick={() => setConfirmDelete(s.id)}>Delete</button>
                      )}
                      <button type="button" className="hx-btn hx-btn--tiny hx-btn--primary" aria-expanded={open === s.id} onClick={() => setUp(s)}>
                        {s.ready ? "Change" : "Set up"}
                      </button>
                    </>
                  )}
                </div>
              </div>

              {result && result !== "testing" && (
                <div className="hx-test-msg" role="status" style={result.ok ? undefined : { color: "var(--nx-error)", background: "transparent", borderColor: "currentColor" }}>
                  {result.ok ? "✓ " : "✗ "}{result.text}
                </div>
              )}

              {open === s.id && (
                <form className="hx-key-drawer" onSubmit={(e) => { e.preventDefault(); void save(s); }}>
                  {s.id !== "ollama" && (
                    <div className="hx-input-group">
                      <label className="hx-input-label" htmlFor={`key-${s.id}`}>API key{s.needsKey ? "" : " (if it needs one)"}</label>
                      <input
                        id={`key-${s.id}`}
                        type="password"
                        autoFocus
                        autoComplete="off"
                        className="hx-input"
                        placeholder={s.hasKey ? "Leave empty to keep the saved key" : "Paste the key"}
                        value={draft.key}
                        onChange={(e) => setDraft({ ...draft, key: e.target.value })}
                      />
                    </div>
                  )}
                  <div className="hx-input-group">
                    <label className="hx-input-label" htmlFor={`model-${s.id}`}>Model</label>
                    <input
                      id={`model-${s.id}`}
                      type="text"
                      className="hx-input"
                      list={`models-${s.id}`}
                      placeholder={s.defaultModel || "Name of the model"}
                      value={draft.model}
                      onChange={(e) => setDraft({ ...draft, model: e.target.value })}
                    />
                    <datalist id={`models-${s.id}`}>{models.map((m) => <option key={m} value={m} />)}</datalist>
                  </div>
                  {hasOwnAddress(s) && (
                    <div className="hx-input-group">
                      <label className="hx-input-label" htmlFor={`base-${s.id}`}>Address</label>
                      <input
                        id={`base-${s.id}`}
                        type="text"
                        className="hx-input"
                        placeholder={s.defaultBaseUrl || "https://…/v1"}
                        value={draft.base}
                        onChange={(e) => setDraft({ ...draft, base: e.target.value })}
                      />
                    </div>
                  )}
                  {error && <div className="hx-error" role="alert">{error}</div>}
                  <div className="hx-drawer-actions">
                    {s.keyUrl && <a href={s.keyUrl} target="_blank" rel="noreferrer" className="hx-link-subtle">{s.needsKey ? "Get a key ↗" : "Download ↗"}</a>}
                    <button type="button" className="hx-btn hx-btn--tiny" onClick={() => setOpen(null)}>Cancel</button>
                    <button type="submit" className="hx-btn hx-btn--tiny hx-btn--primary" disabled={busy}>Save</button>
                  </div>
                </form>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
