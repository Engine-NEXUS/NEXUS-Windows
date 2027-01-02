import { useState, useMemo } from "react";
import { usePrList } from "./prListStore";
import { RepoCard, RepoSearch, useAnalyseRepo } from "./repoCards";

export function GitHubStarredView({ onBack }: { onBack: () => void }) {
  const { starred } = usePrList();
  const [searchQuery, setSearchQuery] = useState("");
  const { analyzing, analyse } = useAnalyseRepo();

  const filteredStarred = useMemo(() => {
    const q = searchQuery.toLowerCase();
    if (!q.trim()) return starred;
    return starred.filter((r) => [r.name, r.full_name, r.description, r.language].some((text) => text?.toLowerCase().includes(q)));
  }, [starred, searchQuery]);

  return (
    <div className="gh-subpage-view">
      <div className="gh-subpage-header">
        <button type="button" className="gh-subpage-back" onClick={onBack}>
          ← Back to Feed
        </button>
        <div className="gh-subpage-title-row">
          <h2 className="gh-subpage-heading">Starred Repositories ({filteredStarred.length})</h2>
        </div>
        <p className="gh-subpage-sub">
          Projects and libraries you've bookmarked across GitHub.
        </p>
        <RepoSearch value={searchQuery} onChange={setSearchQuery} placeholder="Search starred repositories..." />
      </div>

      <div className="gh-cards-stack">
        {filteredStarred.length === 0 ? (
          <div className="gh-empty-card">
            <p className="gh-empty-text">No starred repositories found.</p>
          </div>
        ) : (
          filteredStarred.map((item) => (
            <RepoCard
              key={item.id}
              repo={item}
              title={item.full_name}
              starColor="#e3b341"
              analyzing={analyzing}
              onAnalyse={analyse}
              meta={
                item.language && (
                  <div className="gh-lang-pill">
                    <span className="gh-lang-dot" style={{ backgroundColor: item.language_color || "#8b949e" }} />
                    <span className="gh-lang-name">{item.language}</span>
                  </div>
                )
              }
            />
          ))
        )}
      </div>
    </div>
  );
}
