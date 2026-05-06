<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { getOnboardingDraft, type OnboardingDraft } from '../ipc'

const router = useRouter()
const route = useRoute()
const draft = ref<OnboardingDraft | null>(null)

interface NavItem {
  to: string
  label: string
  iconPath: string
}

const items: NavItem[] = [
  {
    to: '/sync',
    label: 'Sync',
    iconPath: 'M21 12a9 9 0 1 1-3-6.7M21 4v5h-5',
  },
  {
    to: '/profiles',
    label: 'Profiles',
    iconPath: 'M3 5h18M3 12h18M3 19h18',
  },
  {
    to: '/history',
    label: 'History',
    iconPath: 'M12 8v5l3 2M12 3a9 9 0 1 0 9 9',
  },
]

const repoLabel = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo.split('/')[1] || c.repo
  return '— not connected —'
})
const repoOwner = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return `github · ${c.repo.split('/')[0]}`
  return ''
})

onMounted(async () => {
  try {
    draft.value = await getOnboardingDraft()
  } catch {
    /* not in tauri */
  }
})

function isActive(to: string) {
  return route.path === to || route.path.startsWith(to + '/')
}

function go(to: string) {
  if (route.path !== to) router.push(to)
}
</script>

<template>
  <aside class="os-sidebar sidebar">
    <div class="os-sidebar-section">Workspace</div>
    <button
      v-for="item in items"
      :key="item.to"
      class="os-nav-item nav-btn"
      :class="{ active: isActive(item.to) }"
      type="button"
      @click="go(item.to)"
    >
      <svg class="os-nav-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
        <path :d="item.iconPath" />
      </svg>
      <span>{{ item.label }}</span>
    </button>

    <div class="os-sidebar-section storage-head">Storage</div>
    <div class="os-nav-item storage-row">
      <span class="os-nav-ico storage-icon">
        <svg width="14" height="14" viewBox="0 0 22 22" fill="currentColor">
          <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" />
        </svg>
      </span>
      <div style="flex: 1; min-width: 0">
        <div class="storage-name">{{ repoLabel }}</div>
        <div class="os-faint storage-sub">{{ repoOwner }}</div>
      </div>
    </div>

    <div style="flex: 1" />

    <button
      class="os-nav-item nav-btn"
      :class="{ active: isActive('/settings') }"
      type="button"
      @click="go('/settings')"
    >
      <svg class="os-nav-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="12" cy="12" r="3" />
        <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
      </svg>
      <span>Settings</span>
    </button>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
}
.nav-btn {
  border: none;
  background: transparent;
  text-align: left;
  font-family: inherit;
  font-size: inherit;
  width: 100%;
  cursor: pointer;
}
.storage-head {
  margin-top: 14px;
}
.storage-row {
  align-items: flex-start;
  cursor: default;
}
.storage-icon {
  margin-top: 1px;
  color: var(--text-muted);
}
.storage-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
  color: var(--text);
}
.storage-sub {
  font-size: 10.5px;
  margin-top: 1px;
}
</style>
