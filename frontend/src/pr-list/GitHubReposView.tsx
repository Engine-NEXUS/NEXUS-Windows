import { useState, useMemo } from "react";
import { usePrList, GitHubRepoCard } from "./prListStore";
import { RepoCard, RepoSearch, useAnalyseRepo } from "./repoCards";

type RepoFilter = "all" | "owner" | "org" | "contributor" | "public" | "private" | "forks";

export function GitHubReposView({ onBack }: { onBack: () => void }) {
  const { repos, currentUser, orgs } = usePrList();
  const [searchQuery, setSearchQuery] = useState("");
  const [activeFilter, setActiveFilter] = useState<RepoFilter>("all");
  const { analyzing, analyse } = useAnalyseRepo();

  const isOrgRepo = (repo: GitHubRepoCard): boolean => {
    if (repo.owner_type && repo.owner_type.toLowerCase() === "organization") return true;
    const oLogin = (repo.owner_login || "").toLowerCase();
    return orgs.some(
      (o) =>
        (o.login && o.login.toLowerCase() === oLogin) ||
        (o.name && o.name.toLowerCase() === oLogin)
    );
  };

  const isOwnerRepo = (repo: GitHubRepoCard): boolean => {
    if (!currentUser) return false;
    return (repo.owner_login || "").toLowerCase() === currentUser.toLowerCase();
  };

  const getRepoRole = (repo: GitHubRepoCard): "owner" | "org" | "contributor" => {
    if (isOwnerRepo(repo)) return "owner";
    if (isOrgRepo(repo)) return "org";
    return "contributor";
  };

  const filteredRepos = useMemo(() => {
    return repos.filter((r) => {
      // Role & Type filter
      if (activeFilter === "owner" && !isOwnerRepo(r)) return false;
      if (activeFilter === "org" && !isOrgRepo(r)) return false;
      if (activeFilter === "contributor" && getRepoRole(r) !== "contributor") return false;
      if (activeFilter === "public" && r.private) return false;
      if (activeFilter === "private" && !r.private) return false;
      if (activeFilter === "forks" && !r.fork) return false;

      const q = searchQuery.toLowerCase();
      if (!q.trim()) return true;
      return [r.name, r.full_name, r.owner_login, r.description, r.language].some((text) => text?.toLowerCase().includes(q));
    });
  }, [repos, activeFilter, searchQuery, currentUser, orgs]);

  return (
    <div className="gh-subpage-view">
      {/* ── Subpage Header ── */}
      <div className="gh-subpage-header">
        <button type="button" className="gh-subpage-back" onClick={onBack}>
          ← Back to Feed
        </button>

        <RepoSearch value={searchQuery} onChange={setSearchQuery} placeholder="Search by repo or owner..." />

        {/* ── Filter Chips: All, Owner, Org, Contributor, Public, Private, Forks ── */}
        <div className="gh-filter-chips-row">
          {(
            [
              { id: "all", label: "All" },
              { id: "owner", label: "Owner" },
              { id: "org", label: "Org" },
              { id: "contributor", label: "Contributor" },
              { id: "public", label: "Public" },
              { id: "private", label: "Private" },
              { id: "forks", label: "Forks" },
            ] as const
          ).map((chip) => (
            <button
              key={chip.id}
              type="button"
              className={`gh-filter-chip ${activeFilter === chip.id ? "gh-filter-chip--active" : ""}`}
              onClick={() => setActiveFilter(chip.id)}
            >
              {chip.label}
            </button>
          ))}
        </div>
      </div>

      {/* ── Repositories Stack ── */}
      <div className="gh-cards-stack">
        {filteredRepos.length === 0 ? (
          <div className="gh-empty-card">
            <p className="gh-empty-text">No repositories match your filter.</p>
          </div>
        ) : (
          filteredRepos.map((repo) => {
            const role = getRepoRole(repo);
            return (
              <RepoCard
                key={repo.id}
                repo={repo}
                title={repo.name}
                analyzing={analyzing}
                onAnalyse={analyse}
                badges={
                  <>
                    <span className={`gh-role-badge gh-role--${role}`}>
                      {role === "owner" ? "Owner" : role === "org" ? "Org" : "Contributor"}
                    </span>
                    <span className={`gh-repo-vis-badge ${repo.private ? "gh-vis--private" : "gh-vis--public"}`}>
                      {repo.private ? "Private" : "Public"}
                    </span>
                    {repo.fork && <span className="gh-repo-vis-badge gh-vis--fork">Fork</span>}
                  </>
                }
              />
            );
          })
        )}
      </div>
    </div>
  );
}
