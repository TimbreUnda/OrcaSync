import { invoke } from '@tauri-apps/api/core'

export type ProfileKind = 'printer' | 'filament' | 'process'

export interface ManifestEntry {
  id: string
  kind: ProfileKind
  path: string
  content_hash: string
}

export interface Manifest {
  schema_version: number
  generated_at: string
  entries: ManifestEntry[]
}

export interface ManifestDiff {
  local_only: ManifestEntry[]
  remote_only: ManifestEntry[]
  conflicting: [ManifestEntry, ManifestEntry][]
}

// ---------------------------------------------------------------------------
// Onboarding / providers
// ---------------------------------------------------------------------------

export type ProviderKind = 'github' | 'git' | 'gdrive' | 'localfs'

export type ProviderKindGroup = 'recommended' | 'cloud'

export interface ProviderKindInfo {
  id: ProviderKind
  label: string
  group: ProviderKindGroup
  desc: string
}

export type ProviderConfig =
  | { kind: 'github'; repo: string; branch: string; auth_ref: string }
  | { kind: 'git'; remote_url: string; branch: string; auth_ref: string }
  | { kind: 'gdrive'; folder_id: string; auth_ref: string }
  | { kind: 'localfs'; root: string }

export interface OnboardingDraft {
  kind: ProviderKind | null
  config: ProviderConfig | null
  encrypt: boolean
  auto_sync: boolean | null
  completed_at: string | null
  updated_at: string | null
}

export const greet = (name: string) => invoke<string>('greet', { name })
export const defaultProfileDir = () => invoke<string>('default_profile_dir')
export const scanLocalManifest = () => invoke<Manifest>('scan_local_manifest')
export const localSyncDiff = (remoteRoot: string) =>
  invoke<ManifestDiff>('local_sync_diff', { remoteRoot })

export const listProviderKinds = () =>
  invoke<ProviderKindInfo[]>('list_provider_kinds')

export const getOnboardingDraft = () =>
  invoke<OnboardingDraft>('get_onboarding_draft')

export const setOnboardingKind = (kind: ProviderKind) =>
  invoke<OnboardingDraft>('set_onboarding_kind', { kind })

export const setOnboardingConfig = (config: ProviderConfig) =>
  invoke<OnboardingDraft>('set_onboarding_config', { config })

export const setOnboardingAutoSync = (autoSync: boolean) =>
  invoke<OnboardingDraft>('set_onboarding_auto_sync', { autoSync })

export const completeOnboarding = () =>
  invoke<OnboardingDraft>('complete_onboarding')

export const setOnboardingEncrypt = (encrypt: boolean) =>
  invoke<OnboardingDraft>('set_onboarding_encrypt', { encrypt })

export const clearOnboardingDraft = () =>
  invoke<void>('clear_onboarding_draft')

export const validateProviderConfig = (config: ProviderConfig) =>
  invoke<void>('validate_provider_config', { config })

// ---------------------------------------------------------------------------
// GitHub OAuth (device flow)
// ---------------------------------------------------------------------------

export interface DeviceCodeStart {
  device_code: string
  user_code: string
  verification_uri: string
  verification_uri_complete: string
  expires_in: number
  interval: number
}

export type DeviceCodePoll =
  | { status: 'authorized'; access_token: string; token_type: string; scope: string }
  | { status: 'pending' }
  | { status: 'slow_down'; interval: number }
  | { status: 'expired' }
  | { status: 'denied' }

export const githubBeginDeviceFlow = () =>
  invoke<DeviceCodeStart>('github_begin_device_flow')

export const githubPollDeviceFlow = (deviceCode: string) =>
  invoke<DeviceCodePoll>('github_poll_device_flow', { deviceCode })

export const githubTokenPresent = () => invoke<boolean>('github_token_present')

export interface GitHubUser {
  login: string
  name: string | null
  avatar_url: string | null
}

export interface GitHubRepo {
  name: string
  full_name: string
  private: boolean
  description: string | null
  default_branch: string
  updated_at: string | null
  pushed_at: string | null
  size: number
  html_url: string
  owner_login: string
  topics: string[]
  is_backup: boolean
}

export const githubFetchUser = () => invoke<GitHubUser>('github_fetch_user')
export const githubListRepos = () => invoke<GitHubRepo[]>('github_list_repos')

// ---------------------------------------------------------------------------
// Sync — status + transfer
// ---------------------------------------------------------------------------

export interface SideStatus {
  last_modified: string | null
  manifest: Manifest | null
}

export interface SyncStatus {
  local: SideStatus
  remote: SideStatus
}

export type ProgressEvent =
  | { step: 'auth' }
  | { step: 'pack'; total: number }
  | { step: 'transfer'; done: number; total: number; file: string }
  | { step: 'verify' }
  | { step: 'done' }
  | { step: 'failed'; message: string }

export const PROGRESS_EVENT = 'sync:progress'

export const getSyncStatus = () => invoke<SyncStatus>('get_sync_status')

export interface ProfileDiff {
  kind: ProfileKind
  id: string
  local: unknown | null
  remote: unknown | null
}

export const getProfileDiff = (kind: ProfileKind, id: string) =>
  invoke<ProfileDiff>('get_profile_diff', { kind, id })
export const startUpload = () => invoke<void>('start_upload')
export const startDownload = () => invoke<void>('start_download')
export const isOrcaRunning = () => invoke<boolean>('is_orca_running')
export const cancelSync = () => invoke<void>('cancel_sync')

export type HistoryAnchor =
  | { kind: 'git'; sha: string }
  | { kind: 'folder'; path: string }

export const rollbackToHistory = (anchor: HistoryAnchor) =>
  invoke<void>('rollback_to_history', { anchor })

// ---------------------------------------------------------------------------
// Host, history, app settings
// ---------------------------------------------------------------------------

export const hostLabel = () => invoke<string>('host_label')

export type HistoryDirection = 'upload' | 'init' | 'rollback'

export interface HistoryEvent {
  id: string
  dir: HistoryDirection
  at: string
  host: string
  files: number
  provider: ProviderKind
  success: boolean
  message: string | null
  anchor?: HistoryAnchor | null
}

export const listHistory = () => invoke<HistoryEvent[]>('list_history')

export interface AppSettings {
  profile_dir_override: string | null
}

export const getAppSettings = () => invoke<AppSettings>('get_app_settings')
export const setProfileDir = (path: string) =>
  invoke<AppSettings>('set_profile_dir', { path })
