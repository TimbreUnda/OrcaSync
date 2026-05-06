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

export const greet = (name: string) => invoke<string>('greet', { name })
export const defaultProfileDir = () => invoke<string>('default_profile_dir')
export const scanLocalManifest = () => invoke<Manifest>('scan_local_manifest')
export const localSyncDiff = (remoteRoot: string) =>
  invoke<ManifestDiff>('local_sync_diff', { remoteRoot })
