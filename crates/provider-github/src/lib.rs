//! GitHub provider — uses libgit2 over HTTPS to commit profile changes to a
//! managed clone of the user's backup repository.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use git2::{Cred, RemoteCallbacks, Repository};
use orcasync_core::{Profile, ProfileKind, ProfileSet};
use orcasync_providers::{
    merge_history, HistoryAnchor, HistoryEvent, ProgressEvent, ProviderError, SideStatus, SyncCtx,
    SyncProvider, SyncReport, SyncStatus, HISTORY_PATH,
};
use serde::{Deserialize, Serialize};

pub struct GitHubProvider {
    pub owner: String,
    pub name: String,
    pub branch: String,
    pub token: String,
    pub repo_dir: PathBuf,
    /// Remote URL. Defaults to `https://github.com/<owner>/<name>.git`;
    /// tests override with `with_remote_url` to point at a local bare repo.
    remote_url_override: Option<String>,
}

impl GitHubProvider {
    /// Build a provider against an `owner/name` GitHub repo. Token is used
    /// as the password for HTTPS basic auth (`x-access-token:<token>`).
    /// `repo_dir` is the local managed clone path.
    pub fn new(
        owner: impl Into<String>,
        name: impl Into<String>,
        branch: impl Into<String>,
        token: impl Into<String>,
        repo_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            owner: owner.into(),
            name: name.into(),
            branch: branch.into(),
            token: token.into(),
            repo_dir: repo_dir.into(),
            remote_url_override: None,
        }
    }

    /// Override the remote URL — primarily for tests against a local bare
    /// repo, where `file://` URLs let us exercise the libgit2 paths
    /// without hitting github.com.
    pub fn with_remote_url(mut self, url: impl Into<String>) -> Self {
        self.remote_url_override = Some(url.into());
        self
    }

    /// Default location for OrcaSync's managed clones. `~/.local/share/...`
    /// on Linux, `%LOCALAPPDATA%\...` on Windows, `~/Library/Application
    /// Support/...` on macOS.
    pub fn default_repo_dir(owner: &str, name: &str) -> Result<PathBuf, ProviderError> {
        let dirs = directories::BaseDirs::new()
            .ok_or_else(|| ProviderError::Other(anyhow::anyhow!("no data dir")))?;
        Ok(dirs
            .data_dir()
            .join("OrcaSync")
            .join("repos")
            .join(format!("{owner}__{name}")))
    }

    fn remote_url(&self) -> String {
        if let Some(url) = &self.remote_url_override {
            return url.clone();
        }
        format!("https://github.com/{}/{}.git", self.owner, self.name)
    }
}

fn map_git(e: git2::Error) -> ProviderError {
    use git2::ErrorClass::{Http, Net, Ssl};
    match e.class() {
        Net | Http | Ssl => ProviderError::Network(e.message().to_string()),
        git2::ErrorClass::Callback if e.message().contains("auth") => {
            ProviderError::Auth(e.message().to_string())
        }
        _ => ProviderError::Other(anyhow::anyhow!(e.message().to_string())),
    }
}

fn open_or_init(repo_dir: &Path, remote_url: &str) -> Result<Repository, git2::Error> {
    if repo_dir.join(".git").exists() {
        return Repository::open(repo_dir);
    }
    std::fs::create_dir_all(repo_dir)
        .map_err(|e| git2::Error::from_str(&format!("create_dir_all: {e}")))?;
    let repo = Repository::init(repo_dir)?;
    repo.remote("origin", remote_url)?;
    Ok(repo)
}

fn auth_callbacks(token: String) -> RemoteCallbacks<'static> {
    let mut cb = RemoteCallbacks::new();
    cb.credentials(move |_url, _user, _types| {
        Cred::userpass_plaintext("x-access-token", &token)
    });
    cb
}

/// Best-effort fetch. An empty remote (newly-created repo with no commits)
/// returns a "couldn't find remote ref" / "empty repo" error from libgit2;
/// we swallow it so callers can treat that as "remote has no manifest yet".
fn fetch_remote(repo: &Repository, branch: &str, token: &str) -> Result<bool, git2::Error> {
    let mut remote = repo.find_remote("origin")?;
    let mut opts = git2::FetchOptions::new();
    opts.remote_callbacks(auth_callbacks(token.to_string()));
    let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    match remote.fetch(&[&refspec], Some(&mut opts), None) {
        Ok(()) => Ok(true),
        Err(e) => {
            let msg = e.message().to_lowercase();
            if msg.contains("empty") || msg.contains("not found") || msg.contains("no such ref") {
                Ok(false)
            } else {
                Err(e)
            }
        }
    }
}

fn read_profiles_from_tree(
    repo: &Repository,
    tree: &git2::Tree,
) -> Result<ProfileSet, ProviderError> {
    let mut set = ProfileSet::default();
    for kind in ProfileKind::ALL {
        let entry = match tree.get_path(Path::new(kind.dir())) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let obj = entry.to_object(repo).map_err(map_git)?;
        let subtree = match obj.as_tree() {
            Some(t) => t.clone(),
            None => continue,
        };
        for sub in subtree.iter() {
            let name = sub.name().unwrap_or("");
            if !name.ends_with(".json") {
                continue;
            }
            let id = name.trim_end_matches(".json").to_string();
            let blob_obj = sub.to_object(repo).map_err(map_git)?;
            let blob = match blob_obj.as_blob() {
                Some(b) => b.clone(),
                None => continue,
            };
            let body: serde_json::Value = serde_json::from_slice(blob.content())
                .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
            let profile = Profile::from_body(id, kind, body)
                .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
            set.profiles.push(profile);
        }
    }
    Ok(set)
}

fn read_remote_profiles(
    repo: &Repository,
    branch: &str,
) -> Result<Option<(ProfileSet, chrono::DateTime<chrono::Utc>)>, ProviderError> {
    let refname = format!("refs/remotes/origin/{branch}");
    let reference = match repo.find_reference(&refname) {
        Ok(r) => r,
        Err(_) => return Ok(None),
    };
    let commit = reference.peel_to_commit().map_err(map_git)?;
    let when = commit.time();
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(when.seconds(), 0)
        .unwrap_or_else(chrono::Utc::now);
    let tree = commit.tree().map_err(map_git)?;
    let set = read_profiles_from_tree(repo, &tree)?;
    Ok(Some((set, dt)))
}

fn read_profiles_at_sha(
    repo: &Repository,
    sha: &str,
) -> Result<ProfileSet, ProviderError> {
    let oid = git2::Oid::from_str(sha)
        .map_err(|e| ProviderError::InvalidConfig(format!("bad commit sha {sha}: {e}")))?;
    let commit = repo
        .find_commit(oid)
        .map_err(|_| ProviderError::Other(anyhow::anyhow!(
            "commit {sha} not found locally — it may have been pruned from the remote"
        )))?;
    let tree = commit.tree().map_err(map_git)?;
    read_profiles_from_tree(repo, &tree)
}

fn build_tree(
    repo: &Repository,
    profiles: &ProfileSet,
    history: &[HistoryEvent],
) -> Result<git2::Oid, ProviderError> {
    use std::collections::BTreeMap;
    let mut by_kind: BTreeMap<&'static str, Vec<&Profile>> = BTreeMap::new();
    for p in &profiles.profiles {
        by_kind.entry(p.kind.dir()).or_default().push(p);
    }
    let mut root_tb = repo.treebuilder(None).map_err(map_git)?;
    for (dir, profs) in by_kind {
        let mut sub_tb = repo.treebuilder(None).map_err(map_git)?;
        for p in profs {
            let bytes = serde_json::to_vec_pretty(&p.body)
                .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
            let oid = repo.blob(&bytes).map_err(map_git)?;
            sub_tb
                .insert(format!("{}.json", p.id), oid, 0o100644)
                .map_err(map_git)?;
        }
        let sub_oid = sub_tb.write().map_err(map_git)?;
        root_tb.insert(dir, sub_oid, 0o040000).map_err(map_git)?;
    }

    // Preserve / write `.orcasync/history.json`. Force-push semantics mean
    // anything not in this tree gets dropped, so we always re-emit the
    // history file when there's anything to keep.
    if !history.is_empty() {
        let bytes = serde_json::to_vec_pretty(history)
            .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let blob_oid = repo.blob(&bytes).map_err(map_git)?;
        let (dir, file) = HISTORY_PATH
            .split_once('/')
            .unwrap_or((".orcasync", "history.json"));
        let mut sub_tb = repo.treebuilder(None).map_err(map_git)?;
        sub_tb.insert(file, blob_oid, 0o100644).map_err(map_git)?;
        let sub_oid = sub_tb.write().map_err(map_git)?;
        root_tb.insert(dir, sub_oid, 0o040000).map_err(map_git)?;
    }

    root_tb.write().map_err(map_git)
}

fn read_history_from_tree(
    repo: &Repository,
    branch: &str,
) -> Result<Vec<HistoryEvent>, ProviderError> {
    let refname = format!("refs/remotes/origin/{branch}");
    let reference = match repo.find_reference(&refname) {
        Ok(r) => r,
        Err(_) => return Ok(Vec::new()),
    };
    let commit = reference.peel_to_commit().map_err(map_git)?;
    let tree = commit.tree().map_err(map_git)?;
    let entry = match tree.get_path(Path::new(HISTORY_PATH)) {
        Ok(e) => e,
        Err(_) => return Ok(Vec::new()),
    };
    let obj = entry.to_object(repo).map_err(map_git)?;
    let blob = match obj.as_blob() {
        Some(b) => b.clone(),
        None => return Ok(Vec::new()),
    };
    serde_json::from_slice(blob.content())
        .map_err(|e| ProviderError::Other(anyhow::anyhow!("parse history.json: {e}")))
}

/// Returns the parent commit SHA — the state immediately before this
/// upload. Used as the rollback anchor on the resulting HistoryEvent.
/// Returns `None` for the very first commit on an empty remote.
fn commit_and_push(
    repo: &Repository,
    branch: &str,
    tree_oid: git2::Oid,
    token: &str,
    msg: &str,
) -> Result<Option<String>, ProviderError> {
    let tree = repo.find_tree(tree_oid).map_err(map_git)?;
    let sig = git2::Signature::now("OrcaSync", "noreply@orcasync.app").map_err(map_git)?;

    let parent_commit = repo
        .find_reference(&format!("refs/remotes/origin/{branch}"))
        .ok()
        .and_then(|r| r.peel_to_commit().ok());
    let parent_sha = parent_commit.as_ref().map(|c| c.id().to_string());
    let parents: Vec<&git2::Commit> = parent_commit.iter().collect();

    let local_ref = format!("refs/heads/{branch}");
    repo.commit(Some(&local_ref), &sig, &sig, msg, &tree, &parents)
        .map_err(map_git)?;

    let mut remote = repo.find_remote("origin").map_err(map_git)?;
    let mut push_opts = git2::PushOptions::new();
    push_opts.remote_callbacks(auth_callbacks(token.to_string()));
    // Force push — Upload always overwrites the remote, by design.
    let refspec = format!("+{local_ref}:{local_ref}");
    remote
        .push(&[&refspec], Some(&mut push_opts))
        .map_err(map_git)?;
    Ok(parent_sha)
}

#[async_trait]
impl SyncProvider for GitHubProvider {
    fn id(&self) -> &str {
        "github"
    }

    async fn status(&self) -> Result<SyncStatus, ProviderError> {
        // --- Local side: scan the OrcaSlicer profile dir.
        let local_root = orcasync_fs::default_orca_user_dir()
            .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let local_root_for_scan = local_root.clone();
        let local_set = tokio::task::spawn_blocking(move || {
            orcasync_fs::scan_profiles(&local_root_for_scan)
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let local_manifest = local_set.manifest();
        let local_manifest_opt = (!local_manifest.entries.is_empty()).then_some(local_manifest);
        let local_root_for_mtime = local_root.clone();
        let local_mtime = tokio::task::spawn_blocking(move || {
            orcasync_fs::dir_last_modified(&local_root_for_mtime)
        })
        .await
        .ok()
        .flatten();

        // --- Remote side: open/init the managed clone, fetch, walk tree.
        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        let remote_status: Result<Option<(ProfileSet, chrono::DateTime<chrono::Utc>)>, ProviderError> =
            tokio::task::spawn_blocking(move || -> Result<_, ProviderError> {
                let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
                let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
                read_remote_profiles(&repo, &branch)
            })
            .await
            .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let (remote_manifest_opt, remote_mtime) = match remote_status? {
            Some((set, dt)) => {
                let m = set.manifest();
                ((!m.entries.is_empty()).then_some(m), Some(dt))
            }
            None => (None, None),
        };

        Ok(SyncStatus {
            local: SideStatus {
                last_modified: local_mtime,
                manifest: local_manifest_opt,
            },
            remote: SideStatus {
                last_modified: remote_mtime,
                manifest: remote_manifest_opt,
            },
        })
    }

    async fn upload(
        &self,
        profiles: &ProfileSet,
        history_append: &[HistoryEvent],
        ctx: &SyncCtx,
    ) -> Result<SyncReport, ProviderError> {
        ctx.emit(ProgressEvent::Auth);
        if self.token.is_empty() {
            return Err(ProviderError::Auth("missing github token".into()));
        }

        let total = profiles.profiles.len() as u32;
        ctx.emit(ProgressEvent::Pack { total });

        // We tick a Transfer event per profile staged; libgit2's network
        // progress comes through the push later in one `Transfer` summary.
        for (i, p) in profiles.profiles.iter().enumerate() {
            if ctx.is_cancelled() {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            ctx.emit(ProgressEvent::Transfer {
                done: (i + 1) as u32,
                total,
                file: p.relative_path(),
            });
        }

        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        let count = profiles.profiles.len();
        let profiles_owned = profiles.clone();
        let history_owned: Vec<HistoryEvent> = history_append.to_vec();
        let cancel = ctx.cancel_flag();

        tokio::task::spawn_blocking(move || -> Result<(), ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            // Fetch first so our commit's parent points at the current remote
            // head (force-push still overwrites — this just keeps history
            // linear when nothing else has happened on the remote).
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            // Capture the parent SHA up front so we can anchor the new
            // history event to "the state immediately before this upload".
            let parent_sha = repo
                .find_reference(&format!("refs/remotes/origin/{branch}"))
                .ok()
                .and_then(|r| r.peel_to_commit().ok())
                .map(|c| c.id().to_string());

            let mut annotated: Vec<HistoryEvent> = Vec::with_capacity(history_owned.len());
            let mut anchored = false;
            for ev in history_owned {
                let mut ev = ev.clone();
                if ev.success && !anchored {
                    if let Some(sha) = parent_sha.clone() {
                        ev.anchor = Some(HistoryAnchor::Git { sha });
                        anchored = true;
                    }
                }
                annotated.push(ev);
            }

            let existing_history = read_history_from_tree(&repo, &branch).unwrap_or_default();
            let merged = merge_history(existing_history, &annotated);
            let tree_oid = build_tree(&repo, &profiles_owned, &merged)?;
            let _new_parent = commit_and_push(
                &repo,
                &branch,
                tree_oid,
                &token,
                &format!("OrcaSync upload — {count} files"),
            )?;
            Ok(())
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))??;

        ctx.emit(ProgressEvent::Verify);
        ctx.emit(ProgressEvent::Done);
        Ok(SyncReport { count })
    }

    async fn read_history(&self) -> Result<Vec<HistoryEvent>, ProviderError> {
        if self.token.is_empty() {
            return Ok(Vec::new());
        }
        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<HistoryEvent>, ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            read_history_from_tree(&repo, &branch)
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?
    }

    async fn read_remote_set(&self) -> Result<Option<ProfileSet>, ProviderError> {
        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        tokio::task::spawn_blocking(move || -> Result<Option<ProfileSet>, ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            Ok(read_remote_profiles(&repo, &branch)?.map(|(set, _)| set))
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?
    }

    async fn append_history(&self, events: &[HistoryEvent]) -> Result<(), ProviderError> {
        if events.is_empty() {
            return Ok(());
        }
        if self.token.is_empty() {
            return Err(ProviderError::Auth("missing github token".into()));
        }
        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        let events_owned: Vec<HistoryEvent> = events.to_vec();

        tokio::task::spawn_blocking(move || -> Result<(), ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            // Reuse existing tree builder: read current profiles + history,
            // merge in the new events, write a tree that preserves the
            // profile contents and updates history.json.
            let current_set = read_remote_profiles(&repo, &branch)?
                .map(|(set, _)| set)
                .unwrap_or_default();
            let existing_history =
                read_history_from_tree(&repo, &branch).unwrap_or_default();
            let merged = merge_history(existing_history, &events_owned);
            let tree_oid = build_tree(&repo, &current_set, &merged)?;
            let _ = commit_and_push(
                &repo,
                &branch,
                tree_oid,
                &token,
                "OrcaSync rollback — history note",
            )?;
            Ok(())
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?
    }

    async fn read_remote_set_at(
        &self,
        anchor: &HistoryAnchor,
        ctx: &SyncCtx,
    ) -> Result<ProfileSet, ProviderError> {
        let sha = match anchor {
            HistoryAnchor::Git { sha } => sha.clone(),
            HistoryAnchor::Folder { .. } => {
                return Err(ProviderError::InvalidConfig(
                    "this history entry has a folder anchor; github cannot restore it".into(),
                ));
            }
        };
        ctx.emit(ProgressEvent::Auth);
        if self.token.is_empty() {
            return Err(ProviderError::Auth("missing github token".into()));
        }
        ctx.emit(ProgressEvent::Pack { total: 0 });

        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        let cancel = ctx.cancel_flag();

        let set = tokio::task::spawn_blocking(move || -> Result<ProfileSet, ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            // Best-effort fetch so older commits still on the branch are
            // brought in, then look up the commit by SHA directly.
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            read_profiles_at_sha(&repo, &sha)
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))??;

        let total = set.profiles.len() as u32;
        for (i, p) in set.profiles.iter().enumerate() {
            if ctx.is_cancelled() {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            ctx.emit(ProgressEvent::Transfer {
                done: (i + 1) as u32,
                total,
                file: p.relative_path(),
            });
        }
        ctx.emit(ProgressEvent::Verify);
        ctx.emit(ProgressEvent::Done);
        Ok(set)
    }

    async fn download(&self, ctx: &SyncCtx) -> Result<ProfileSet, ProviderError> {
        ctx.emit(ProgressEvent::Auth);
        if self.token.is_empty() {
            return Err(ProviderError::Auth("missing github token".into()));
        }
        ctx.emit(ProgressEvent::Pack { total: 0 });

        let repo_dir = self.repo_dir.clone();
        let remote_url = self.remote_url();
        let branch = self.branch.clone();
        let token = self.token.clone();
        let cancel = ctx.cancel_flag();

        let set = tokio::task::spawn_blocking(move || -> Result<ProfileSet, ProviderError> {
            let repo = open_or_init(&repo_dir, &remote_url).map_err(map_git)?;
            let _ = fetch_remote(&repo, &branch, &token).map_err(map_git)?;
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            match read_remote_profiles(&repo, &branch)? {
                Some((set, _)) => Ok(set),
                None => Err(ProviderError::Other(anyhow::anyhow!(
                    "remote is empty — nothing to download"
                ))),
            }
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))??;

        // Stream a Transfer event per file as we report what's coming back.
        let total = set.profiles.len() as u32;
        for (i, p) in set.profiles.iter().enumerate() {
            if ctx.is_cancelled() {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            ctx.emit(ProgressEvent::Transfer {
                done: (i + 1) as u32,
                total,
                file: p.relative_path(),
            });
        }

        ctx.emit(ProgressEvent::Verify);
        ctx.emit(ProgressEvent::Done);
        Ok(set)
    }
}

/// Result of a (currently shape-only) GitHub repo lookup. The wizard's
/// "Sign in" / "Choose repo" screens will populate `exists` from a real API
/// call later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoInfo {
    pub owner: String,
    pub name: String,
    pub default_branch: String,
    pub exists: Option<bool>,
}

/// Validate the `owner/name` shape the GitHub tile expects. Does not hit the
/// network yet.
pub async fn validate_repo(repo: &str) -> Result<RepoInfo, ProviderError> {
    let trimmed = repo.trim().trim_end_matches('/');
    let (owner, name) = trimmed.split_once('/').ok_or_else(|| {
        ProviderError::InvalidConfig(format!("expected `owner/name`, got `{repo}`"))
    })?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return Err(ProviderError::InvalidConfig(format!(
            "malformed repo `{repo}`"
        )));
    }
    Ok(RepoInfo {
        owner: owner.to_owned(),
        name: name.to_owned(),
        default_branch: "main".to_owned(),
        exists: None,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitRemoteInfo {
    pub remote_url: String,
    pub host: Option<String>,
    pub scheme: GitRemoteScheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GitRemoteScheme {
    Https,
    Ssh,
}

/// Recognise the URL shapes git itself accepts. Used by the "Git custom
/// remote" tile's next screen.
pub async fn parse_git_remote(url: &str) -> Result<GitRemoteInfo, ProviderError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(ProviderError::InvalidConfig("empty url".into()));
    }
    let (scheme, host) = if let Some(rest) = url.strip_prefix("https://") {
        let host = rest
            .split('/')
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        (GitRemoteScheme::Https, host)
    } else if let Some(rest) = url.strip_prefix("git@") {
        let host = rest
            .split(':')
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        (GitRemoteScheme::Ssh, host)
    } else if let Some(rest) = url.strip_prefix("ssh://") {
        let host = rest
            .trim_start_matches("git@")
            .split(['/', ':'])
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        (GitRemoteScheme::Ssh, host)
    } else {
        return Err(ProviderError::InvalidConfig(format!(
            "unsupported git remote: `{url}` (expected https://, ssh://, or git@host:...)"
        )));
    };
    Ok(GitRemoteInfo {
        remote_url: url.to_owned(),
        host,
        scheme,
    })
}

// ---------------------------------------------------------------------------
// OAuth Device Flow
// ---------------------------------------------------------------------------
//
// GitHub's device flow is the canonical browser-based auth path for desktop
// apps that can't expose a public redirect URI. Endpoints documented at
// <https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow>.

const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const VERIFICATION_URI: &str = "https://github.com/login/device";

/// Result of POST /login/device/code — carries everything the wizard needs to
/// drive the rest of the flow: the URL+code to show the user, plus the
/// `device_code` we'll exchange for a token once they've authorized.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeStart {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    /// `verification_uri` with `?user_code=...` appended — opening this in a
    /// browser pre-fills the form so the user only has to click Authorize.
    pub verification_uri_complete: String,
    pub expires_in: u64,
    /// Seconds the polling client must wait between `poll_device_flow` calls.
    pub interval: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DeviceCodePoll {
    /// Token obtained — the wizard advances.
    Authorized {
        access_token: String,
        token_type: String,
        scope: String,
    },
    /// User hasn't completed the browser step yet — keep polling.
    Pending,
    /// We polled too aggressively. The interval has been bumped — caller
    /// should respect the new value.
    SlowDown { interval: u64 },
    /// `device_code` is no longer accepted — restart the flow.
    Expired,
    /// User clicked "Cancel" / declined.
    Denied,
}

/// Request a device code. The returned struct carries the URL to open in the
/// browser and the `device_code` to feed back into `poll_device_flow`.
pub async fn begin_device_flow(
    client_id: &str,
    scope: &str,
) -> Result<DeviceCodeStart, ProviderError> {
    #[derive(Deserialize)]
    struct Resp {
        device_code: String,
        user_code: String,
        verification_uri: String,
        expires_in: u64,
        interval: u64,
    }
    let resp: Resp = reqwest::Client::new()
        .post(DEVICE_CODE_URL)
        .header("Accept", "application/json")
        .form(&[("client_id", client_id), ("scope", scope)])
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?
        .error_for_status()
        .map_err(|e| ProviderError::Auth(e.to_string()))?
        .json()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?;

    let verification_uri_complete = format!("{VERIFICATION_URI}?user_code={}", resp.user_code);
    Ok(DeviceCodeStart {
        device_code: resp.device_code,
        user_code: resp.user_code,
        verification_uri: resp.verification_uri,
        verification_uri_complete,
        expires_in: resp.expires_in,
        interval: resp.interval,
    })
}

/// Poll once for completion. Caller drives the loop and the timing — keeps
/// the IPC contract simple (one round-trip per tick) and lets the UI cancel.
pub async fn poll_device_flow(
    client_id: &str,
    device_code: &str,
) -> Result<DeviceCodePoll, ProviderError> {
    let body: serde_json::Value = reqwest::Client::new()
        .post(ACCESS_TOKEN_URL)
        .header("Accept", "application/json")
        .form(&[
            ("client_id", client_id),
            ("device_code", device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?
        .json()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?;

    if let Some(token) = body.get("access_token").and_then(|v| v.as_str()) {
        return Ok(DeviceCodePoll::Authorized {
            access_token: token.to_owned(),
            token_type: body
                .get("token_type")
                .and_then(|v| v.as_str())
                .unwrap_or("bearer")
                .to_owned(),
            scope: body
                .get("scope")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned(),
        });
    }
    match body.get("error").and_then(|v| v.as_str()) {
        Some("authorization_pending") => Ok(DeviceCodePoll::Pending),
        Some("slow_down") => Ok(DeviceCodePoll::SlowDown {
            interval: body.get("interval").and_then(|v| v.as_u64()).unwrap_or(5),
        }),
        Some("expired_token") => Ok(DeviceCodePoll::Expired),
        Some("access_denied") => Ok(DeviceCodePoll::Denied),
        Some(other) => Err(ProviderError::Auth(other.to_owned())),
        None => Err(ProviderError::Auth(
            "unexpected response from github token endpoint".into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// REST API — discover existing repos
// ---------------------------------------------------------------------------

const API_BASE: &str = "https://api.github.com";
const API_USER_AGENT: &str = "orcasync";

fn auth_client(token: &str) -> Result<reqwest::Client, ProviderError> {
    use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
    let mut h = HeaderMap::new();
    let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|e| ProviderError::Auth(e.to_string()))?;
    auth.set_sensitive(true);
    h.insert(AUTHORIZATION, auth);
    h.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    h.insert(USER_AGENT, HeaderValue::from_static(API_USER_AGENT));
    h.insert(
        "X-GitHub-Api-Version",
        HeaderValue::from_static("2022-11-28"),
    );
    reqwest::Client::builder()
        .default_headers(h)
        .build()
        .map_err(|e| ProviderError::Network(e.to_string()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubUser {
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

pub async fn fetch_user(token: &str) -> Result<GitHubUser, ProviderError> {
    auth_client(token)?
        .get(format!("{API_BASE}/user"))
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?
        .error_for_status()
        .map_err(|e| ProviderError::Auth(e.to_string()))?
        .json::<GitHubUser>()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))
}

/// Topic that marks a repo as an OrcaSync backup. Users add this on the
/// repo's "About" panel; we use it as the default filter on the Discover
/// screen so we don't drown the user in unrelated repositories.
pub const ORCASYNC_TOPIC: &str = "orcasync";
/// Substring users can drop into a repo description as a fallback marker
/// when they can't (or don't want to) edit topics.
pub const ORCASYNC_DESC_MARKER: &str = "[orcasync]";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubRepo {
    pub name: String,
    pub full_name: String,
    pub private: bool,
    pub description: Option<String>,
    pub default_branch: String,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    /// Size in KB as reported by the API.
    pub size: u64,
    pub html_url: String,
    pub owner_login: String,
    pub topics: Vec<String>,
    /// True when the repo carries the OrcaSync topic or marker — these are
    /// the ones the Discover screen surfaces by default.
    pub is_backup: bool,
}

/// List repositories the authenticated user owns / collaborates on. Sorted
/// most-recently-pushed first to match the Discover screen's expectation
/// that "recently active" repos float to the top.
pub async fn list_user_repos(token: &str) -> Result<Vec<GitHubRepo>, ProviderError> {
    #[derive(Deserialize)]
    struct Owner {
        login: String,
    }
    #[derive(Deserialize)]
    struct RawRepo {
        name: String,
        full_name: String,
        private: bool,
        description: Option<String>,
        default_branch: String,
        updated_at: Option<String>,
        pushed_at: Option<String>,
        size: u64,
        html_url: String,
        owner: Owner,
        #[serde(default)]
        topics: Vec<String>,
    }

    let client = auth_client(token)?;
    let mut out: Vec<GitHubRepo> = Vec::new();
    // GitHub paginates at 100 per page. 3 pages = 300 repos, plenty for a
    // typical user; if someone has more we'd reach for the Link header.
    for page in 1u32..=3 {
        let raws: Vec<RawRepo> = client
            .get(format!("{API_BASE}/user/repos"))
            .query(&[
                ("per_page", "100"),
                ("sort", "pushed"),
                ("direction", "desc"),
                ("affiliation", "owner,collaborator"),
                ("page", &page.to_string()),
            ])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?
            .error_for_status()
            .map_err(|e| ProviderError::Auth(e.to_string()))?
            .json()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        let last_page = raws.len() < 100;
        out.extend(raws.into_iter().map(|r| {
            let is_backup = r
                .topics
                .iter()
                .any(|t| t.eq_ignore_ascii_case(ORCASYNC_TOPIC))
                || r.description
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_lowercase().contains(ORCASYNC_DESC_MARKER));
            GitHubRepo {
                name: r.name,
                full_name: r.full_name,
                private: r.private,
                description: r.description,
                default_branch: r.default_branch,
                updated_at: r.updated_at,
                pushed_at: r.pushed_at,
                size: r.size,
                html_url: r.html_url,
                owner_login: r.owner.login,
                topics: r.topics,
                is_backup,
            }
        }));
        if last_page {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn validate_repo_accepts_owner_name() {
        let r = validate_repo("octocat/hello").await.unwrap();
        assert_eq!(r.owner, "octocat");
        assert_eq!(r.name, "hello");
    }

    #[tokio::test]
    async fn validate_repo_rejects_garbage() {
        assert!(validate_repo("just-a-name").await.is_err());
        assert!(validate_repo("a/b/c").await.is_err());
        assert!(validate_repo("/x").await.is_err());
    }

    /// End-to-end exercise of the libgit2 path against a local bare repo.
    /// Skips network. Verifies upload→upload→rollback round-trip and that
    /// the parent-SHA anchor written on upload N actually resolves to the
    /// state from upload N-1.
    #[tokio::test(flavor = "multi_thread")]
    async fn rollback_roundtrip_against_bare_repo() {
        use orcasync_core::{Profile, ProfileKind, ProfileSet};
        use orcasync_providers::{
            HistoryAnchor, HistoryDirection, HistoryEvent, ProviderKind, SyncCtx, SyncProvider,
        };

        let tmp = tempfile::tempdir().unwrap();
        let bare = tmp.path().join("upstream.git");
        // Create the upstream as a bare repo. libgit2 push needs a real
        // bare repo on the other end of the wire (file:// or local path).
        git2::Repository::init_bare(&bare).unwrap();
        // libgit2 accepts an absolute local path directly as the remote URL
        // on every platform, which avoids the file:// URL bikeshed on
        // Windows (drive-letter paths trip the parser).
        let bare_url = bare.display().to_string();

        let clone_dir = tmp.path().join("clone");
        let provider = GitHubProvider::new(
            "test-owner",
            "test-repo",
            "main",
            // file:// transport doesn't auth-check, but the upload path
            // bails on empty token. Provide any non-empty value.
            "fake-token",
            clone_dir,
        )
        .with_remote_url(&bare_url);

        let ctx = SyncCtx::noop();

        // Upload v1.
        let mut set_v1 = ProfileSet::default();
        set_v1.profiles.push(
            Profile::from_body("p1".into(), ProfileKind::Printer, json!({"v": 1})).unwrap(),
        );
        let ev1 = HistoryEvent {
            id: uuid::Uuid::new_v4(),
            dir: HistoryDirection::Init,
            at: chrono::Utc::now(),
            host: "h1".into(),
            files: 1,
            provider: ProviderKind::GitHub,
            success: true,
            message: None,
            anchor: None,
        };
        provider.upload(&set_v1, &[ev1], &ctx).await.unwrap();

        // Upload v2.
        let mut set_v2 = ProfileSet::default();
        set_v2.profiles.push(
            Profile::from_body("p1".into(), ProfileKind::Printer, json!({"v": 2})).unwrap(),
        );
        let ev2 = HistoryEvent {
            id: uuid::Uuid::new_v4(),
            dir: HistoryDirection::Upload,
            at: chrono::Utc::now(),
            host: "h1".into(),
            files: 1,
            provider: ProviderKind::GitHub,
            success: true,
            message: None,
            anchor: None,
        };
        provider.upload(&set_v2, &[ev2], &ctx).await.unwrap();

        // History should now contain both events; the v2 event should have
        // a Git anchor pointing at the parent of v2 (= v1's commit).
        let hist = provider.read_history().await.unwrap();
        assert_eq!(hist.len(), 2, "expected two history entries: {hist:#?}");
        let v2 = hist
            .iter()
            .find(|e| e.dir == HistoryDirection::Upload)
            .expect("upload event present");
        let anchor = v2.anchor.clone().expect("v2 should have Git anchor");
        let HistoryAnchor::Git { sha } = &anchor else {
            panic!("expected Git anchor, got {anchor:?}");
        };
        assert_eq!(sha.len(), 40, "sha should be a full 40-char hex");

        // Roll back via the anchor — should yield v1's profile body.
        let restored = provider.read_remote_set_at(&anchor, &ctx).await.unwrap();
        assert_eq!(restored.profiles.len(), 1);
        assert_eq!(restored.profiles[0].body["v"], 1);

        // append_history should let rollback record itself without losing
        // the profile contents.
        let rollback_event = HistoryEvent {
            id: uuid::Uuid::new_v4(),
            dir: HistoryDirection::Rollback,
            at: chrono::Utc::now(),
            host: "h1".into(),
            files: 1,
            provider: ProviderKind::GitHub,
            success: true,
            message: Some("test rollback".into()),
            anchor: Some(anchor),
        };
        provider
            .append_history(&[rollback_event])
            .await
            .unwrap();

        let after = provider.read_history().await.unwrap();
        assert_eq!(after.len(), 3);
        assert!(after.iter().any(|e| e.dir == HistoryDirection::Rollback));

        // And the current remote set is still v2 — append_history must not
        // have clobbered the profiles.
        let current = provider.read_remote_set().await.unwrap().unwrap();
        assert_eq!(current.profiles.len(), 1);
        assert_eq!(current.profiles[0].body["v"], 2);
    }

    #[tokio::test]
    async fn parse_git_remote_recognises_schemes() {
        let h = parse_git_remote("https://gitlab.com/o/r.git")
            .await
            .unwrap();
        assert_eq!(h.scheme, GitRemoteScheme::Https);
        assert_eq!(h.host.as_deref(), Some("gitlab.com"));

        let s = parse_git_remote("git@gitea.example.com:o/r.git")
            .await
            .unwrap();
        assert_eq!(s.scheme, GitRemoteScheme::Ssh);
        assert_eq!(s.host.as_deref(), Some("gitea.example.com"));

        assert!(parse_git_remote("file:///wat").await.is_err());
    }
}
