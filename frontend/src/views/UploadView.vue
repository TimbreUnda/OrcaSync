<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  getOnboardingDraft,
  hostLabel,
  scanLocalManifest,
  startUpload,
  type Manifest,
  type OnboardingDraft,
} from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'

const router = useRouter()
const draft = ref<OnboardingDraft | null>(null)
const manifest = ref<Manifest | null>(null)
const host = ref<string>('this device')
const saveSnapshot = ref(true)

onMounted(async () => {
  try {
    const [d, m, h] = await Promise.all([
      getOnboardingDraft(),
      scanLocalManifest().catch(() => null),
      hostLabel().catch(() => 'this device'),
    ])
    draft.value = d
    manifest.value = m
    host.value = h
  } catch {
    /* not in tauri */
  }
})

const repo = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo
  return 'orcaslicer-cfg'
})
const repoShort = computed(() => repo.value.split('/').pop() ?? repo.value)

const counts = computed(() => {
  const m = { printer: 0, filament: 0, process: 0 }
  for (const e of manifest.value?.entries ?? []) m[e.kind]++
  return m
})
const total = computed(() => manifest.value?.entries.length ?? 0)

function onConfirm() {
  // Navigate first so the Progress screen is mounted in time to receive the
  // first events from the backend. The IPC call resolves only when the
  // upload finishes; failures arrive as a `failed` ProgressEvent.
  router.push('/sync/progress?dir=upload')
  void startUpload()
}
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <button class="os-btn os-btn-ghost" type="button" style="padding-left: 6px" @click="router.back()">
        ← Sync
      </button>
      <span class="os-toolbar-sub">·</span>
      <div class="os-toolbar-title">Upload to remote</div>
    </div>

    <div class="os-content content">
      <div class="os-card transfer-card">
        <div class="endpoint">
          <span class="endpoint-icon" style="background: var(--accent-soft); color: var(--accent)">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
            </svg>
          </span>
          <div style="font-size: 12px">
            <div class="os-h3">From</div>
            <div style="font-weight: 600">{{ host }}</div>
          </div>
        </div>
        <span class="arrow">
          <svg width="100%" height="20" viewBox="0 0 200 20" preserveAspectRatio="none" fill="none">
            <path d="M2 10h190" stroke="currentColor" stroke-width="1.5" stroke-dasharray="3 4" />
            <path d="M186 5l8 5-8 5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </span>
        <div class="endpoint" style="text-align: right">
          <div style="font-size: 12px">
            <div class="os-h3">To</div>
            <div class="os-mono" style="font-weight: 600">{{ repoShort }}</div>
          </div>
          <span class="endpoint-icon" style="background: var(--bg-sunk); color: var(--text-muted)">
            <svg width="14" height="14" viewBox="0 0 22 22" fill="currentColor">
              <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" />
            </svg>
          </span>
        </div>
      </div>

      <div class="os-card os-card-tight warn-card">
        <span style="color: var(--warn); margin-top: 1px">
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 1.5l7 12.5H1z" />
            <path d="M8 6.5v3.5M8 12.2v.1" />
          </svg>
        </span>
        <div style="font-size: 12.5px; line-height: 1.5">
          <strong style="font-weight: 600">This will overwrite the remote backup.</strong>
          <div class="os-muted" style="margin-top: 4px">
            Any changes made on other machines since you last synced will be lost.
          </div>
        </div>
      </div>

      <div class="os-card" style="padding: 0">
        <div class="will-head">
          <span class="os-h3">Will upload</span>
          <span class="os-mono os-faint" style="font-size: 11px">{{ total }} files</span>
        </div>
        <div class="will-grid">
          <div class="stat">
            <div class="stat-n os-mono">{{ counts.printer }}</div>
            <div class="os-faint stat-l">printers</div>
          </div>
          <div class="stat">
            <div class="stat-n os-mono">{{ counts.filament }}</div>
            <div class="os-faint stat-l">filaments</div>
          </div>
          <div class="stat">
            <div class="stat-n os-mono">{{ counts.process }}</div>
            <div class="os-faint stat-l">processes</div>
          </div>
        </div>
      </div>

      <label class="snapshot-row">
        <input v-model="saveSnapshot" type="checkbox" style="margin-top: 2px" />
        <div>
          Save a snapshot of the current remote first
          <span class="os-faint" style="font-size: 11.5px">· you can roll back from History</span>
        </div>
      </label>
    </div>

    <div class="os-footer">
      <span class="os-footer-info os-faint" style="font-size: 12px">
        Uploading to <span class="os-mono" style="color: var(--text)">{{ repo }}</span>
      </span>
      <button class="os-btn os-btn-ghost" type="button" @click="router.back()">Cancel</button>
      <button class="os-btn os-btn-primary" type="button" @click="onConfirm">
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M8 14V5M4 9l4-4 4 4M2 2h12" />
        </svg>
        Upload &amp; overwrite
      </button>
    </div>
  </AppShell>
</template>

<style scoped>
.content {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-width: 560px;
}
.transfer-card {
  padding: 18px;
  display: flex;
  gap: 14px;
  align-items: center;
}
.endpoint {
  display: flex;
  align-items: center;
  gap: 8px;
}
.endpoint-icon {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.arrow {
  flex: 1;
  color: var(--accent);
}
.warn-card {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  background: var(--warn-soft);
  border: 1px solid color-mix(in oklch, var(--warn) 30%, transparent);
}
.will-head {
  padding: 10px 14px;
  border-bottom: 1px solid var(--line);
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.will-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  padding: 14px;
  gap: 14px;
}
.stat {
  text-align: center;
}
.stat-n {
  font-size: 22px;
  font-weight: 600;
}
.stat-l {
  font-size: 11px;
}
.snapshot-row {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  font-size: 12.5px;
  cursor: default;
}
</style>
