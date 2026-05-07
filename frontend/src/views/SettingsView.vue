<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  clearOnboardingDraft,
  defaultProfileDir,
  getAppSettings,
  getOnboardingDraft,
  hostLabel,
  listHistory,
  setOnboardingEncrypt,
  setProfileDir,
  type AppSettings,
  type HistoryEvent,
  type OnboardingDraft,
} from '../ipc'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'
import { formatRelative } from '../lib/format'

const router = useRouter()
const draft = ref<OnboardingDraft | null>(null)
const profileDir = ref<string>('—')
const settings = ref<AppSettings | null>(null)
const host = ref<string>('this device')
const history = ref<HistoryEvent[]>([])
const folderError = ref<string>('')

const repo = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return `github.com/${c.repo}`
  return '— not configured —'
})
const owner = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo.split('/')[0]
  return ''
})

const lastSync = computed(() => {
  const ev = history.value.find((e) => e.success)
  return ev?.at ?? null
})

const profileDirSub = computed(() =>
  settings.value?.profile_dir_override ? 'Custom path' : 'Auto-detected',
)

const storageSub = computed(() => {
  if (!owner.value) return 'Not connected'
  const last = lastSync.value ? formatRelative(lastSync.value) : '—'
  return `Connected as ${owner.value} · last sync ${last}`
})

const checkInterval = ref<'0' | '5' | '30' | '60' | 'launch'>('30')
const notifyOnRemote = ref(true)
const snapshotBefore = ref(true)
const encrypt = computed(() => draft.value?.encrypt ?? false)

async function refresh() {
  const [d, p, s, h, hist] = await Promise.all([
    getOnboardingDraft(),
    defaultProfileDir().catch(() => '—'),
    getAppSettings().catch(() => ({ profile_dir_override: null }) as AppSettings),
    hostLabel().catch(() => 'this device'),
    listHistory().catch(() => [] as HistoryEvent[]),
  ])
  draft.value = d
  profileDir.value = p
  settings.value = s
  host.value = h
  history.value = hist
}

onMounted(async () => {
  try {
    await refresh()
  } catch {
    /* not in tauri */
  }
})

async function onChangeFolder() {
  folderError.value = ''
  try {
    const picked = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: profileDir.value !== '—' ? profileDir.value : undefined,
    })
    if (!picked || typeof picked !== 'string') return
    await setProfileDir(picked)
    await refresh()
  } catch (e: unknown) {
    folderError.value = e instanceof Error ? e.message : String(e)
  }
}

async function toggleEncrypt() {
  if (!draft.value) return
  draft.value = await setOnboardingEncrypt(!encrypt.value)
}

async function disconnect() {
  await clearOnboardingDraft().catch(() => {})
  router.push('/')
}
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <div class="os-toolbar-title">Settings</div>
    </div>

    <div class="os-content" style="max-width: 560px">
      <div class="os-card section-card">
        <div class="section-head"><div class="os-h3">Storage</div></div>
        <div class="storage-row">
          <div class="os-provider-icon">
            <svg width="18" height="18" viewBox="0 0 22 22" fill="currentColor">
              <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" />
            </svg>
          </div>
          <div style="flex: 1; min-width: 0">
            <div class="os-mono storage-name">{{ repo }}</div>
            <div class="os-faint storage-sub">{{ storageSub }}</div>
          </div>
          <button class="os-btn" type="button" @click="router.push('/onboarding/discover')">Change…</button>
          <button class="os-btn os-btn-danger" type="button" @click="disconnect">Disconnect</button>
        </div>
      </div>

      <div class="os-card section-card">
        <div class="section-head"><div class="os-h3">Auto-check</div></div>
        <div class="section-body">
          <div class="row">
            <div class="row-text">
              <div class="row-title">Check the remote for updates</div>
              <div class="os-faint row-sub">
                We'll only notify you — uploading and downloading are always manual.
              </div>
            </div>
            <select v-model="checkInterval" class="os-input" style="width: 160px; height: 28px">
              <option value="0">Never</option>
              <option value="5">Every 5 minutes</option>
              <option value="30">Every 30 minutes</option>
              <option value="60">Every hour</option>
              <option value="launch">On app launch</option>
            </select>
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-title">Notify when remote is newer</div>
              <div class="os-faint row-sub">
                Show a system notification when another machine pushes changes.
              </div>
            </div>
            <button
              type="button"
              class="toggle"
              :class="{ on: notifyOnRemote }"
              :aria-pressed="notifyOnRemote"
              @click="notifyOnRemote = !notifyOnRemote"
            >
              <span class="knob" />
            </button>
          </div>
        </div>
      </div>

      <div class="os-card section-card">
        <div class="section-head"><div class="os-h3">Safety</div></div>
        <div class="section-body">
          <div class="row">
            <div class="row-text">
              <div class="row-title">Snapshot before overwriting</div>
              <div class="os-faint row-sub">
                Always save a local copy before uploading or downloading. You can roll back from
                History.
              </div>
            </div>
            <button
              type="button"
              class="toggle"
              :class="{ on: snapshotBefore }"
              :aria-pressed="snapshotBefore"
              @click="snapshotBefore = !snapshotBefore"
            >
              <span class="knob" />
            </button>
          </div>
          <div class="row">
            <div class="row-text">
              <div class="row-title">Encrypt files in transit and at rest</div>
              <div class="os-faint row-sub">
                Profiles are encrypted with a key derived from your account password.
              </div>
            </div>
            <button
              type="button"
              class="toggle"
              :class="{ on: encrypt }"
              :aria-pressed="encrypt"
              @click="toggleEncrypt"
            >
              <span class="knob" />
            </button>
          </div>
        </div>
      </div>

      <div class="os-card section-card">
        <div class="section-head"><div class="os-h3">Local profiles</div></div>
        <div class="local-row">
          <span style="color: var(--text-muted)">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
            </svg>
          </span>
          <div style="flex: 1; min-width: 0">
            <div class="os-mono local-path">{{ profileDir }}</div>
            <div class="os-faint storage-sub">{{ profileDirSub }}</div>
            <div v-if="folderError" class="folder-error">{{ folderError }}</div>
          </div>
          <button class="os-btn" type="button" @click="onChangeFolder">Change folder…</button>
        </div>
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.section-card {
  padding: 0;
  margin-bottom: 16px;
}
.section-head {
  padding: 12px 14px;
  border-bottom: 1px solid var(--line);
}
.section-body {
  padding: 14px;
}
.storage-row,
.local-row {
  padding: 14px;
  display: flex;
  align-items: center;
  gap: 12px;
}
.storage-name {
  font-weight: 600;
  font-size: 13px;
}
.storage-sub {
  font-size: 11.5px;
  margin-top: 2px;
}
.local-path {
  font-size: 12.5px;
}
.folder-error {
  font-size: 11.5px;
  color: var(--err);
  margin-top: 4px;
}
.row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 0;
  border-bottom: 1px solid var(--line);
}
.row:last-child {
  border-bottom: none;
}
.row-text {
  flex: 1;
}
.row-title {
  font-size: 12.5px;
  font-weight: 500;
}
.row-sub {
  font-size: 11.5px;
  margin-top: 2px;
  line-height: 1.4;
}
.toggle {
  width: 32px;
  height: 18px;
  border-radius: 9px;
  background: var(--line-strong);
  position: relative;
  flex: 0 0 32px;
  border: none;
  padding: 0;
  cursor: pointer;
  transition: background 0.15s;
}
.toggle.on {
  background: var(--accent);
}
.knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 7px;
  background: #fff;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
  transition: left 0.15s;
}
.toggle.on .knob {
  left: 16px;
}
</style>
