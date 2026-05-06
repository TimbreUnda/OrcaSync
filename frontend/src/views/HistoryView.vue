<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { getOnboardingDraft, type OnboardingDraft } from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'

const draft = ref<OnboardingDraft | null>(null)

onMounted(async () => {
  try {
    draft.value = await getOnboardingDraft()
  } catch {
    /* not in tauri */
  }
})

const repo = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo.split('/').pop() ?? c.repo
  return 'orcaslicer-cfg'
})

interface Event {
  dir: 'up' | 'dn' | 'init'
  title: string
  when: string
  files: number
  here?: boolean
  who: string
}

const events: Event[] = [
  { dir: 'up', title: 'Uploaded from This Mac', when: 'today, 14:02', files: 142, here: true, who: 'maker · This Mac' },
  { dir: 'dn', title: 'Downloaded to This Mac', when: 'yesterday, 09:18', files: 148, who: 'maker · This Mac' },
  { dir: 'up', title: 'Uploaded from workshop-pi', when: 'Apr 28, 18:14', files: 138, who: 'workshop-pi' },
  { dir: 'up', title: 'Uploaded from This Mac', when: 'Apr 21, 11:02', files: 132, who: 'maker · This Mac' },
  { dir: 'init', title: 'Backup created', when: 'Apr 12, 16:40', files: 128, who: 'maker · This Mac' },
]

function iconColor(dir: Event['dir']) {
  if (dir === 'up') return 'var(--accent)'
  if (dir === 'dn') return 'var(--ok)'
  return 'var(--text-muted)'
}

function iconPath(dir: Event['dir']) {
  if (dir === 'up') return 'M8 14V5M4 9l4-4 4 4'
  if (dir === 'dn') return 'M8 2v9M4 7l4 4 4-4'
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
      <div class="os-tl tl">
        <div v-for="(c, i) in events" :key="i" class="os-tl-row tl-row">
          <span class="os-tl-dot" :class="{ current: c.here }" />
          <div class="os-card event-card">
            <span class="event-icon" :style="{ color: iconColor(c.dir) }">
              <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                <path :d="iconPath(c.dir)" />
              </svg>
            </span>
            <div style="flex: 1; min-width: 0">
              <div class="event-head">
                <span class="event-title">{{ c.title }}</span>
                <span v-if="c.here" class="os-pill os-pill-accent">CURRENT</span>
              </div>
              <div class="os-faint event-meta">
                <span>{{ c.when }}</span>
                <span>·</span>
                <span>{{ c.who }}</span>
                <span>·</span>
                <span>{{ c.files }} files</span>
              </div>
            </div>
            <button
              v-if="!c.here"
              class="os-btn os-btn-ghost"
              type="button"
              style="height: 26px; font-size: 11px"
            >
              Roll back to here…
            </button>
          </div>
        </div>
      </div>

      <div class="os-faint footer-note">
        History is stored locally. Rolling back replaces both local and remote with the snapshot
        from that moment.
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
.footer-note {
  font-size: 11.5px;
  margin-top: 14px;
  text-align: center;
}
</style>
