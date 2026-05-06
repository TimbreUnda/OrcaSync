//! GitHub provider — uses git over HTTPS/SSH to commit profile changes.

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};
use serde::{Deserialize, Serialize};

pub struct GitHubProvider {
    pub repo_url: String,
    pub branch: String,
}

impl GitHubProvider {
    pub fn new(repo_url: impl Into<String>, branch: impl Into<String>) -> Self {
        Self {
            repo_url: repo_url.into(),
            branch: branch.into(),
        }
    }
}

#[async_trait]
impl SyncProvider for GitHubProvider {
    fn id(&self) -> &str {
        "github"
    }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "github.list: not yet implemented"
        )))
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "github.pull: not yet implemented"
        )))
    }

    async fn push(&self, _profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "github.push: not yet implemented"
        )))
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

#[cfg(test)]
mod tests {
    use super::*;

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
