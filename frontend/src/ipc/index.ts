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
  | { kind: 'google-drive'; folder_id: string; auth_ref: string }
  | { kind: 'local-fs'; root: string }

export interface OnboardingDraft {
  kind: ProviderKind | null
  config: ProviderConfig | null
  encrypt: boolean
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

export const setOnboardingEncrypt = (encrypt: boolean) =>
  invoke<OnboardingDraft>('set_onboarding_encrypt', { encrypt })

export const clearOnboardingDraft = () =>
  invoke<void>('clear_onboarding_draft')

export const validateProviderConfig = (config: ProviderConfig) =>
  invoke<void>('validate_provider_config', { config })
