<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  getOnboardingDraft,
  getSyncStatus,
  hostLabel,
  listHistory,
  startDownload,
  startUpload,
  type HistoryEvent,
  type ManifestEntry,
  type OnboardingDraft,
  type ProfileKind,
  type SyncStatus,
} from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'
import { formatRelative, formatStamp } from '../lib/format'

type SyncState = 'synced' | 'local-newer' | 'remote-newer' | 'first-time'

const router = useRouter()
const draft = ref<OnboardingDraft | null>(null)
const status = ref<SyncStatus | null>(null)
const host = ref<string>('this device')
const history = ref<HistoryEvent[]>([])
const checking = ref(false)
const errorMessage = ref('')

const state = computed<SyncState>(() => {
  const s = status.value
  if (!s) return 'first-time'
  const lm = s.local.last_modified ? Date.parse(s.local.last_modified) : null
  const rm = s.remote.last_modified ? Date.parse(s.remote.last_modified) : null
  if (lm === null && rm === null) return 'first-time'
  if (lm === null) return 'remote-newer'
  if (rm === null) return 'local-newer'
  // Manifests match → in sync regardless of mtimes (handles "downloaded just
  // now, but git's commit time is from yesterday").
  if (manifestsMatch(s)) return 'synced'
  if (Math.abs(lm - rm) < 1500) return 'synced'
  return lm > rm ? 'local-newer' : 'remote-newer'
})

function manifestsMatch(s: SyncStatus): boolean {
  const l = s.local.manifest?.entries ?? []
  const r = s.remote.manifest?.entries ?? []
  // Empty + empty isn't "in sync" — it's "we found nothing on either side",
  // which usually means a misconfigured profile path. Defer to mtime logic.
  if (l.length === 0 && r.length === 0) return false
  if (l.length !== r.length) return false
  const key = (e: { kind: string; id: string }) => `${e.kind}/${e.id}`
  const lm = new Map(l.map((e) => [key(e), e.content_hash]))
  for (const e of r) {
    if (lm.get(key(e)) !== e.content_hash) return false
  }
  return true
}

async function load() {
  checking.value = true
  errorMessage.value = ''
  try {
    const [d, s, h, hist] = await Promise.all([
      getOnboardingDraft(),
      getSyncStatus().catch((e: unknown) => {
        errorMessage.value = e instanceof Error ? e.message : String(e)
        return null
      }),
      hostLabel().catch(() => 'this device'),
      listHistory().catch(() => [] as HistoryEvent[]),
    ])
    draft.value = d
    status.value = s
    host.value = h
    history.value = hist
  } catch (e: unknown) {
    errorMessage.value = e instanceof Error ? e.message : String(e)
  } finally {
    checking.value = false
  }
}

onMounted(load)

const repoLabel = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo.split('/')[1] || c.repo
  return 'remote'
})

// Most-recent successful sync from this host — preferred anchor for
// "last updated" since profile-dir mtime changes on any local edit.
const lastLocalSync = computed(() => {
  const ev = history.value.find((e) => e.success && e.host === host.value)
  return ev?.at ?? null
})

const local = computed(() => {
  const anchor = lastLocalSync.value ?? status.value?.local.last_modified ?? null
  return {
    label: host.value,
    when: formatStamp(anchor),
    sub: anchor ? formatRelative(anchor) : 'Never synced',
  }
})

const remote = computed(() => {
  const rm = status.value?.remote.last_modified ?? null
  return {
    label: repoLabel.value,
    when: formatStamp(rm),
    sub: rm ? formatRelative(rm) : 'Empty backup',
  }
})

interface Center {
  color: string
  soft: string
  iconPath: string
  title: string
  detail: string
}

const center = computed<Center>(() => {
  switch (state.value) {
    case 'synced':
      return {
        color: 'var(--ok)',
        soft: 'var(--ok-soft)',
        iconPath: 'M3 8.5L6.5 12 13 4.5',
        title: 'In sync',
        detail: 'Both copies match',
      }
    case 'local-newer':
      return {
        color: 'var(--accent)',
        soft: 'var(--accent-soft)',
        iconPath: 'M8 14V5M4 9l4-4 4 4',
        title: 'Local is newer',
        detail: "You have changes that aren't on the remote yet",
      }
    case 'remote-newer':
      return {
        color: 'var(--warn)',
        soft: 'var(--warn-soft)',
        iconPath: 'M8 2v9M4 7l4 4 4-4',
        title: 'Remote is newer',
        detail: 'Another machine pushed changes',
      }
    default:
      return {
        color: 'var(--text-muted)',
        soft: 'var(--bg-sunk)',
        iconPath: 'M8 3v10M3 8h10',
        title: 'Nothing uploaded yet',
        detail: 'Your first sync will populate the backup',
      }
  }
})

const action = computed(() => {
  switch (state.value) {
    case 'first-time':
      return { primary: 'upload' as const, reason: 'Upload your local profiles to start using this backup.' }
    case 'local-newer':
      return {
        primary: 'upload' as const,
        reason: 'Your local profiles are newer than the remote. Upload to overwrite the remote copy.',
      }
    case 'remote-newer':
      return {
        primary: 'download' as const,
        reason: 'The remote was updated from another machine. Download to overwrite your local copy.',
      }
    default:
      return { primary: null, reason: "Both copies match. There's nothing to sync right now." }
  }
})

const isSynced = computed(() => state.value === 'synced')
const isFirst = computed(() => state.value === 'first-time')
const counts = computed(() => {
  const m = { printer: 0, filament: 0, process: 0 }
  for (const e of status.value?.local.manifest?.entries ?? []) m[e.kind]++
  return m
})

type ChangeKind = 'add' | 'mod' | 'del'
interface PendingChange {
  kind: ChangeKind
  entry: ManifestEntry
}

const entryKey = (e: { kind: string; id: string }) => `${e.kind}/${e.id}`

const pendingChanges = computed<PendingChange[]>(() => {
  const s = status.value
  if (!s) return []
  const local = s.local.manifest?.entries ?? []
  const remote = s.remote.manifest?.entries ?? []
  const remoteMap = new Map(remote.map((e) => [entryKey(e), e]))
  const localMap = new Map(local.map((e) => [entryKey(e), e]))
  const out: PendingChange[] = []
  for (const e of local) {
    const r = remoteMap.get(entryKey(e))
    if (!r) out.push({ kind: 'add', entry: e })
    else if (r.content_hash !== e.content_hash) out.push({ kind: 'mod', entry: e })
  }
  for (const e of remote) {
    if (!localMap.has(entryKey(e))) out.push({ kind: 'del', entry: e })
  }
  return out
})

const KIND_LABELS: Record<ProfileKind, string> = {
  printer: 'Printers',
  filament: 'Filaments',
  process: 'Process',
}

interface KindStat {
  kind: ProfileKind
  label: string
  value: number
  added: number
  modified: number
  removed: number
}

const kindStats = computed<KindStat[]>(() => {
  const kinds: ProfileKind[] = ['printer', 'filament', 'process']
  return kinds.map((k) => {
    const changes = pendingChanges.value.filter((c) => c.entry.kind === k)
    return {
      kind: k,
      label: KIND_LABELS[k],
      value: counts.value[k],
      added: changes.filter((c) => c.kind === 'add').length,
      modified: changes.filter((c) => c.kind === 'mod').length,
      removed: changes.filter((c) => c.kind === 'del').length,
    }
  })
})

function changeBadgeLabel(k: ChangeKind) {
  return k === 'add' ? 'added' : k === 'mod' ? 'modified' : 'removed'
}

function statSummary(s: KindStat): { tone: '' | 'ok' | 'warn' | 'err'; text: string } {
  const parts: string[] = []
  if (s.added) parts.push(`${s.added} added`)
  if (s.modified) parts.push(`${s.modified} modified`)
  if (s.removed) parts.push(`${s.removed} removed`)
  if (!parts.length) return { tone: '', text: 'in sync' }
  const tone: 'ok' | 'warn' | 'err' = s.modified ? 'warn' : s.removed ? 'err' : 'ok'
  return { tone, text: parts.join(' · ') }
}

const reasonBg = computed(() => {
  if (isSynced.value) return 'var(--ok-soft)'
  if (state.value === 'first-time') return 'var(--bg-sunk)'
  if (state.value === 'remote-newer') return 'var(--warn-soft)'
  return 'var(--accent-soft)'
})
const reasonColor = computed(() => {
  if (isSynced.value) return 'var(--ok)'
  if (state.value === 'remote-newer') return 'var(--warn)'
  return 'var(--accent)'
})

type ConfirmKind = 'upload' | 'download'
const confirmKind = ref<ConfirmKind | null>(null)
const confirmError = ref<string | null>(null)
const confirmRunning = ref(false)

function onUpload() {
  confirmError.value = null
  confirmKind.value = 'upload'
}
function onDownload() {
  confirmError.value = null
  confirmKind.value = 'download'
}
function closeConfirm() {
  if (confirmRunning.value) return
  confirmKind.value = null
  confirmError.value = null
}
async function runConfirm() {
  const kind = confirmKind.value
  if (!kind || confirmRunning.value) return
  confirmError.value = null
  confirmRunning.value = true
  try {
    if (kind === 'upload') await startUpload()
    else await startDownload()
    confirmKind.value = null
    router.push(`/sync/progress?dir=${kind}`)
  } catch (e) {
    confirmError.value = e instanceof Error ? e.message : String(e)
  } finally {
    confirmRunning.value = false
  }
}
function openDiff(entry: ManifestEntry) {
  router.push({ name: 'diff', params: { kind: entry.kind, id: entry.id } })
}
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <div class="os-toolbar-title">Sync</div>
      <span class="os-toolbar-sub">·</span>
      <span class="os-toolbar-sub">{{ repoLabel }}</span>
      <div style="flex: 1" />
      <button class="os-btn" type="button" :disabled="checking" @click="load">
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 12a9 9 0 1 1-3-6.7M21 4v5h-5" />
        </svg>
        {{ checking ? 'Checking…' : 'Check now' }}
      </button>
    </div>

    <div v-if="errorMessage" class="os-card os-card-tight error-banner">
      <span class="os-dot os-dot-err" />
      <span>{{ errorMessage }}</span>
    </div>

    <div class="os-content">
      <div class="hero">
        <div class="side" :class="{ newer: state === 'local-newer' }">
          <span v-if="state === 'local-newer'" class="newer-pill os-pill os-pill-accent">NEWER</span>
          <div class="side-head">
            <div class="side-icon">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
              </svg>
            </div>
            <div style="flex: 1; min-width: 0">
              <div class="os-h3 side-eyebrow">Local</div>
              <div class="side-name">{{ local.label }}</div>
            </div>
          </div>
          <div class="os-h3 side-eyebrow">Last updated</div>
          <div class="side-when os-mono">{{ local.when }}</div>
          <div class="os-faint side-sub">{{ local.sub }}</div>
        </div>

        <div class="center-col">
          <div class="center-icon" :style="{ background: center.soft, color: center.color }">
            <svg width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
              <path :d="center.iconPath" />
            </svg>
          </div>
          <div class="center-title" :style="{ color: center.color }">{{ center.title }}</div>
        </div>

        <div class="side" :class="{ newer: state === 'remote-newer' }">
          <span v-if="state === 'remote-newer'" class="newer-pill os-pill os-pill-warn">NEWER</span>
          <div class="side-head">
            <div class="side-icon">
              <svg width="16" height="16" viewBox="0 0 22 22" fill="currentColor">
                <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" />
              </svg>
            </div>
            <div style="flex: 1; min-width: 0">
              <div class="os-h3 side-eyebrow">Remote</div>
              <div class="side-name">{{ remote.label }}</div>
            </div>
          </div>
          <div class="os-h3 side-eyebrow">Last updated</div>
          <div class="side-when os-mono">{{ remote.when }}</div>
          <div class="os-faint side-sub">{{ remote.sub }}</div>
        </div>
      </div>

      <div class="reason os-card os-card-tight" :style="{ background: reasonBg }">
        <span :style="{ color: reasonColor }">
          <svg v-if="isSynced" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 8.5L6.5 12 13 4.5" />
          </svg>
          <svg v-else width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 1.5l7 12.5H1z" />
            <path d="M8 6.5v3.5M8 12.2v.1" />
          </svg>
        </span>
        <div class="reason-text">{{ action.reason }}</div>
      </div>

      <div class="action-grid">
        <button
          type="button"
          class="action-tile"
          :class="{ emphasis: action.primary === 'upload' }"
          :disabled="isSynced"
          @click="onUpload"
        >
          <div class="action-head">
            <span class="action-icon">
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 14V5M4 9l4-4 4 4M2 2h12" />
              </svg>
            </span>
            <div style="flex: 1">
              <div class="action-title">Upload</div>
              <div class="action-direction os-mono">Local → Remote</div>
            </div>
            <span v-if="action.primary === 'upload'" class="action-badge">RECOMMENDED</span>
          </div>
          <div class="action-sub">Replace the remote backup with this device's profiles.</div>
        </button>

        <button
          type="button"
          class="action-tile"
          :class="{ emphasis: action.primary === 'download' }"
          :disabled="isSynced || isFirst"
          @click="onDownload"
        >
          <div class="action-head">
            <span class="action-icon">
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 2v9M4 7l4 4 4-4M2 14h12" />
              </svg>
            </span>
            <div style="flex: 1">
              <div class="action-title">Download</div>
              <div class="action-direction os-mono">Remote → Local</div>
            </div>
            <span v-if="action.primary === 'download'" class="action-badge">RECOMMENDED</span>
          </div>
          <div class="action-sub">Replace this device's profiles with the remote backup.</div>
        </button>
      </div>

      <div class="stat-grid">
        <div v-for="s in kindStats" :key="s.kind" class="os-card stat-card">
          <div class="os-h3 stat-label">{{ s.label }}</div>
          <div class="os-mono stat-value">{{ s.value }}</div>
          <div class="stat-sub">
            <span v-if="statSummary(s).tone" class="os-dot" :class="`os-dot-${statSummary(s).tone}`" />
            <span class="os-muted">{{ statSummary(s).text }}</span>
          </div>
        </div>
      </div>

      <div v-if="!isFirst" class="os-card pending-card">
        <div class="pending-head">
          <span class="os-h2">Pending local changes</span>
          <span class="os-faint pending-count">
            {{ pendingChanges.length || 'none' }}
          </span>
        </div>
        <div v-if="pendingChanges.length === 0" class="pending-empty os-faint">
          No differences between local profiles and the remote backup.
        </div>
        <div v-else class="os-list">
          <button
            v-for="c in pendingChanges"
            :key="`${c.kind}/${c.entry.kind}/${c.entry.id}`"
            class="os-list-row hover pending-row"
            type="button"
            @click="openDiff(c.entry)"
          >
            <span class="os-badge" :class="`os-badge-${c.kind}`">{{ changeBadgeLabel(c.kind) }}</span>
            <div style="flex: 1; min-width: 0">
              <div class="pending-name">{{ c.entry.id }}</div>
              <div class="os-faint pending-sub">
                <span class="os-mono">{{ KIND_LABELS[c.entry.kind] }}</span>
                <span> · </span>
                <span class="os-mono pending-hash">{{ c.entry.content_hash.slice(0, 8) }}</span>
              </div>
            </div>
            <span class="pending-chevron os-faint" aria-hidden="true">›</span>
          </button>
        </div>
      </div>

      <div class="footer-meta">
        <span class="os-faint">Auto-check every 30 min</span>
      </div>
    </div>

      <div v-if="confirmKind" class="modal-backdrop" @click.self="closeConfirm">
        <div class="modal os-card" role="dialog" aria-modal="true">
          <div class="modal-head">
            <span
              class="modal-icon"
              :class="confirmKind === 'upload' ? 'modal-icon-upload' : 'modal-icon-download'"
            >
              <svg v-if="confirmKind === 'upload'" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 14V5M4 9l4-4 4 4M2 2h12" />
              </svg>
              <svg v-else width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 2v9M4 7l4 4 4-4M2 14h12" />
              </svg>
            </span>
            <div>
              <div class="os-h2">
                {{ confirmKind === 'upload' ? 'Upload to remote?' : 'Download from remote?' }}
              </div>
              <div class="os-faint modal-sub">
                {{
                  confirmKind === 'upload'
                    ? `Replace ${repoLabel} with this device's profiles.`
                    : `Replace this device's profiles with ${repoLabel}.`
                }}
              </div>
            </div>
          </div>
          <div class="modal-body os-faint">
            <span style="color: var(--warn); display: inline-flex; vertical-align: middle; margin-right: 6px">
              <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M8 1.5l7 12.5H1z" />
                <path d="M8 6.5v3.5M8 12.2v.1" />
              </svg>
            </span>
            {{
              confirmKind === 'upload'
                ? 'Anything on the remote that differs will be overwritten.'
                : 'Local changes that aren’t on the remote will be lost.'
            }}
          </div>
          <div v-if="confirmError" class="modal-error">
            {{ confirmError }}
          </div>
          <div class="modal-actions">
            <button class="os-btn" type="button" :disabled="confirmRunning" @click="closeConfirm">Cancel</button>
            <button class="os-btn os-btn-primary" type="button" :disabled="confirmRunning" @click="runConfirm">
              {{
                confirmRunning
                  ? 'Starting…'
                  : confirmKind === 'upload'
                    ? 'Upload & overwrite'
                    : 'Download & overwrite'
              }}
            </button>
          </div>
        </div>
      </div>
  </AppShell>
</template>

<style scoped>
.os-content {
  padding: 22px;
}
.error-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0 22px;
  background: var(--err-soft);
  border-color: transparent;
  font-size: 12.5px;
}
.hero {
  display: flex;
  align-items: stretch;
  gap: 12px;
  margin-bottom: 18px;
}
.side {
  flex: 1;
  background: var(--bg-elev);
  border: 1px solid var(--line);
  border-radius: var(--radius);
  padding: 18px;
  position: relative;
  box-shadow: var(--shadow-sm);
  transition: border-color 0.15s, box-shadow 0.15s;
}
.side.newer {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.newer-pill {
  position: absolute;
  top: 10px;
  right: 10px;
  font-size: 10px;
}
.side-head {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
}
.side-icon {
  width: 36px;
  height: 36px;
  border-radius: 9px;
  background: var(--bg-sunk);
  color: var(--text-muted);
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 0 0 36px;
}
.side-eyebrow {
  margin-bottom: 2px;
}
.side-name {
  font-size: 13px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.side-when {
  font-size: 17px;
  font-weight: 600;
  letter-spacing: -0.01em;
}
.side-sub {
  font-size: 11.5px;
  margin-top: 2px;
}
.center-col {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-width: 56px;
  gap: 8px;
}
.center-icon {
  width: 44px;
  height: 44px;
  border-radius: 22px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.center-title {
  font-size: 11px;
  font-weight: 600;
  text-align: center;
  white-space: nowrap;
}
.reason {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
  border-color: transparent !important;
  border: none;
}
.reason-text {
  flex: 1;
  font-size: 12.5px;
  line-height: 1.45;
  color: var(--text);
}
.action-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.action-tile {
  text-align: left;
  padding: 16px;
  border-radius: var(--radius);
  border: 1px solid var(--line);
  background: var(--bg-elev);
  color: var(--text);
  box-shadow: var(--shadow-sm);
  font: inherit;
  display: flex;
  flex-direction: column;
  gap: 8px;
  cursor: pointer;
  transition: border-color 0.12s, box-shadow 0.12s;
}
.action-tile:hover:not(:disabled) {
  border-color: var(--accent);
}
.action-tile:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.action-tile.emphasis {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-fg);
  box-shadow: 0 4px 14px color-mix(in oklch, var(--accent) 30%, transparent);
}
.action-head {
  display: flex;
  align-items: center;
  gap: 10px;
}
.action-icon {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  background: var(--bg-sunk);
  color: var(--text);
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 0 0 32px;
}
.action-tile.emphasis .action-icon {
  background: rgba(255, 255, 255, 0.18);
  color: var(--accent-fg);
}
.action-title {
  font-size: 15px;
  font-weight: 600;
}
.action-direction {
  font-size: 11px;
  margin-top: 2px;
  opacity: 0.65;
}
.action-tile.emphasis .action-direction {
  opacity: 0.85;
}
.action-badge {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  opacity: 0.85;
}
.action-sub {
  font-size: 12.5px;
  line-height: 1.45;
  opacity: 0.75;
}
.action-tile.emphasis .action-sub {
  opacity: 0.9;
}
.stat-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
  margin-top: 18px;
}
.stat-card {
  padding: 14px;
}
.stat-label {
  margin-bottom: 10px;
}
.stat-value {
  font-size: 26px;
  font-weight: 600;
  letter-spacing: -0.02em;
  line-height: 1;
}
.stat-sub {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  font-size: 11.5px;
}
.pending-card {
  margin-top: 12px;
  padding: 0;
}
.pending-head {
  display: flex;
  align-items: center;
  padding: 12px 16px;
  border-bottom: 1px solid var(--line);
}
.pending-count {
  margin-left: 8px;
  font-size: 11.5px;
}
.pending-empty {
  padding: 18px 16px;
  font-size: 12.5px;
}
.pending-name {
  font-size: 12.5px;
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pending-sub {
  font-size: 11px;
  margin-top: 2px;
}
.pending-hash {
  font-size: 10.5px;
}
.pending-row {
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  font: inherit;
  color: inherit;
  cursor: pointer;
}
.pending-row:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
.pending-chevron {
  font-size: 18px;
  line-height: 1;
  padding: 0 4px;
}
.modal-backdrop {
  position: fixed;
  inset: 0;
  background: color-mix(in oklch, #000 35%, transparent);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.modal {
  width: min(380px, calc(100vw - 32px));
  padding: 18px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
}
.modal-head {
  display: flex;
  gap: 12px;
  align-items: flex-start;
}
.modal-icon {
  width: 32px;
  height: 32px;
  flex: 0 0 32px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.modal-icon-upload {
  background: var(--accent-soft);
  color: var(--accent);
}
.modal-icon-download {
  background: var(--warn-soft);
  color: var(--warn);
}
.modal-sub {
  font-size: 12.5px;
  margin-top: 2px;
}
.modal-body {
  font-size: 12.5px;
  line-height: 1.5;
  background: var(--bg-sunk);
  padding: 10px 12px;
  border-radius: 8px;
}
.modal-error {
  font-size: 12px;
  line-height: 1.5;
  color: var(--err);
  background: color-mix(in oklch, var(--err) 10%, transparent);
  border: 1px solid color-mix(in oklch, var(--err) 30%, transparent);
  border-radius: 8px;
  padding: 8px 10px;
}
.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 4px;
}
.footer-meta {
  display: flex;
  justify-content: flex-end;
  padding: 14px 4px 0;
  border-top: 1px solid var(--line);
  margin-top: 18px;
  font-size: 12px;
}
</style>
