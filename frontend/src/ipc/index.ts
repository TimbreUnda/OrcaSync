import { invoke } from '@tauri-apps/api/core'

export const greet = (name: string) => invoke<string>('greet', { name })
export const defaultProfileDir = () => invoke<string>('default_profile_dir')
