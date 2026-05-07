<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import {
  getOnboardingDraft,
  hostLabel,
  listHistory,
  type HistoryEvent,
  type OnboardingDraft,
} from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'
import { formatRelative, formatStamp } from '../lib/format'

const draft = ref<OnboardingDraft | null>(null)
const host = ref<string>('this device')
const events = ref<HistoryEvent[]>([])

onMounted(async () => {
  try {
    const [d, h, hist] = await Promise.all([
      getOnboardingDraft(),
      hostLabel().catch(() => 'this device'),
      listHistory().catch(() => [] as HistoryEvent[]),
    ])
    draft.value = d
    host.value = h
    events.value = hist
  } catch {
    /* not in tauri */
  }
})

const repo = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo.split('/').pop() ?? c.repo
  return 'orcaslicer-cfg'
})

interface Row {
  id: string
  dir: 'up' | 'init'
  title: string
  when: string
  whenStamp: string
  files: number
  here: boolean
  who: string
  failed: boolean
  message: string | null
}

const rows = computed<Row[]>(() => {
  const list = events.value
  // CURRENT marker = latest successful entry from this host.
  const currentId = list.find((e) => e.success && e.host === host.value)?.id
  return list.map<Row>((e) => {
    const dir: Row['dir'] = e.dir === 'init' ? 'init' : 'up'
    let title: string
    if (!e.success) {
      title = `Upload failed on ${e.host}`
    } else if (e.dir === 'init') {
      title = `Backup created from ${e.host}`
    } else {
      title = `Uploaded from ${e.host}`
    }
    return {
      id: e.id,
      dir,
      title,
      when: formatRelative(e.at),
      whenStamp: formatStamp(e.at),
      files: e.files,
      here: e.id === currentId,
      who: e.host,
      failed: !e.success,
      message: e.message,
    }
  })
})

function iconColor(row: Row) {
  if (row.failed) return 'var(--err)'
  if (row.dir === 'up') return 'var(--accent)'
  return 'var(--text-muted)'
}

function iconPath(dir: Row['dir']) {
  if (dir === 'up') return 'M8 14V5M4 9l4-4 4 4'
  return 'M8 3v10M3 8h10'
}
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <div class="os-toolbar-title">History</div>
      <span class="os-toolbar-sub">·</span>
      <span class="os-toolbar-sub">{{ repo }}</span>
    </div>

    <div class="os-content">
      <div v-if="rows.length === 0" class="empty">
        <div class="os-faint" style="font-size: 12.5px">
          No sync activity yet — your first upload will appear here.
        </div>
      </div>
      <div v-else class="os-tl tl">
        <div v-for="c in rows" :key="c.id" class="os-tl-row tl-row">
          <span class="os-tl-dot" :class="{ current: c.here }" />
          <div class="os-card event-card">
            <span class="event-icon" :style="{ color: iconColor(c) }">
              <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path :d="iconPath(c.dir)" />
              </svg>
            </span>
            <div style="flex: 1; min-width: 0">
              <div class="event-head">
                <span class="event-title">{{ c.title }}</span>
                <span v-if="c.here" class="os-pill os-pill-accent">CURRENT</span>
                <span v-if="c.failed" class="os-pill os-pill-err">FAILED</span>
              </div>
              <div class="os-faint event-meta">
                <span :title="c.whenStamp">{{ c.when }}</span>
                <span>·</span>
                <span>{{ c.who }}</span>
                <span v-if="!c.failed">·</span>
                <span v-if="!c.failed">{{ c.files }} files</span>
              </div>
              <div v-if="c.failed && c.message" class="os-faint fail-msg">{{ c.message }}</div>
            </div>
          </div>
        </div>
      </div>

      <div class="os-faint footer-note">
        History is stored on the remote — every machine sees the same timeline.
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.tl {
  padding-left: 22px;
}
.tl-row {
  padding: 12px 0;
}
.event-card {
  padding: 12px 14px;
  display: flex;
  gap: 14px;
  align-items: center;
}
.event-icon {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  background: var(--bg-sunk);
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 0 0 28px;
}
.event-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 2px;
}
.event-title {
  font-weight: 500;
  font-size: 13px;
}
.event-meta {
  font-size: 11.5px;
  display: flex;
  gap: 8px;
}
.fail-msg {
  font-size: 11.5px;
  margin-top: 4px;
}
.empty {
  padding: 60px 22px;
  text-align: center;
}
.footer-note {
  font-size: 11.5px;
  margin-top: 14px;
  text-align: center;
}
</style>
