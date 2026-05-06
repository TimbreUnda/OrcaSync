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
