<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  getOnboardingDraft,
  listProviderKinds,
  setOnboardingKind,
  type ProviderKind,
  type ProviderKindInfo,
} from '../ipc'

const router = useRouter()

type IconKey = 'hub' | 'git' | 'drive' | 'nas'

const ICON_BY_KIND: Record<ProviderKind, IconKey> = {
  github: 'hub',
  git: 'git',
  gdrive: 'drive',
  localfs: 'nas',
}

const FALLBACK_KINDS: ProviderKindInfo[] = [
  { id: 'github', label: 'GitHub', group: 'recommended', desc: 'Versioned · diffs · branches' },
  { id: 'git', label: 'Git (custom remote)', group: 'recommended', desc: 'Self-hosted, GitLab, Gitea…' },
  { id: 'gdrive', label: 'Google Drive', group: 'cloud', desc: 'Snapshots in a folder you choose' },
  { id: 'localfs', label: 'Local folder / NAS', group: 'cloud', desc: 'Syncthing, Dropbox folder, SMB share' },
]

const kinds = ref<ProviderKindInfo[]>(FALLBACK_KINDS)
const selected = ref<ProviderKind | null>(null)

const recommended = computed(() => kinds.value.filter((k) => k.group === 'recommended'))
const cloud = computed(() => kinds.value.filter((k) => k.group === 'cloud'))
const canContinue = computed(() => selected.value !== null)

const steps = ['Choose storage', 'Authenticate', 'Pick backup']
const currentStep = 0

onMounted(async () => {
  try {
    const [catalog, draft] = await Promise.all([
      listProviderKinds(),
      getOnboardingDraft(),
    ])
    if (catalog.length > 0) kinds.value = catalog
    if (draft.kind) selected.value = draft.kind
  } catch {
    // Running outside Tauri (pure `vite dev` in a browser) — keep fallback
    // catalog and an unselected state.
  }
})

async function select(id: ProviderKind) {
  const previous = selected.value
  selected.value = id
  try {
    const draft = await setOnboardingKind(id)
    selected.value = draft.kind
  } catch {
    selected.value = previous
  }
}

function onContinue() {
  if (!selected.value) return
  if (selected.value === 'github') {
    router.push('/auth/github')
  }
}
</script>

<template>
  <div class="os-window os-light" style="height: 100vh">
    <div class="os-titlebar">
      <div class="os-titlebar-title">
        <span class="os-logo" style="color: var(--accent)">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none">
            <path d="M4 14c0-5 4-9 9-9 1 0 2 .15 3 .5-3 1-5 4-5 7 0 1 .2 1.8.5 2.5C9 16 6.5 15.5 4 14z" fill="currentColor" opacity=".9" />
            <circle cx="14.5" cy="9.5" r="1" fill="var(--bg)" />
            <path d="M3 18c3 1.5 7 1.5 10 0s7-1.5 10 0" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none" opacity=".6" />
          </svg>
        </span>
        <span>OrcaSync</span>
        <span style="color: var(--text-faint)">— Setup</span>
      </div>
      <div class="os-titlebar-controls">
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
      </div>
    </div>

    <div class="os-main">
      <div class="os-steps">
        <div
          v-for="(s, i) in steps"
          :key="s"
          class="os-step"
          :class="{ done: i < currentStep, current: i === currentStep }"
        >
          <span class="os-step-num">
            <svg v-if="i < currentStep" width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 8.5L6.5 12 13 4.5" />
            </svg>
            <template v-else>{{ i + 1 }}</template>
          </span>
          <span class="os-step-label">{{ s }}</span>
        </div>
      </div>

      <div class="os-content" style="padding: 28px 60px">
        <h2 class="os-h1" style="margin-bottom: 6px">Where should we store your profiles?</h2>
        <p class="os-muted" style="margin-top: 0; margin-bottom: 22px; font-size: 12.5px">
          You stay signed in — OrcaSync just pushes and pulls. You can change this later.
        </p>

        <h3 class="os-h3" style="margin-bottom: 10px">Recommended</h3>
        <div class="provider-grid">
          <button
            v-for="p in recommended"
            :key="p.id"
            class="os-provider"
            :class="{ selected: selected === p.id }"
            type="button"
            @click="select(p.id)"
          >
            <div class="os-provider-icon" style="color: var(--text-muted)">
              <svg v-if="ICON_BY_KIND[p.id] === 'hub'" width="22" height="22" viewBox="0 0 22 22" fill="none">
                <rect x="2" y="2" width="18" height="18" rx="4" fill="currentColor" opacity=".15" />
                <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" fill="currentColor" />
              </svg>
              <svg v-else-if="ICON_BY_KIND[p.id] === 'git'" width="22" height="22" viewBox="0 0 22 22" fill="none">
                <circle cx="6" cy="11" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4" />
                <circle cx="16" cy="6" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4" />
                <circle cx="16" cy="16" r="2.2" fill="none" stroke="currentColor" stroke-width="1.4" />
                <path d="M8.2 11h5.6M14 7.5L8 14.5" stroke="currentColor" stroke-width="1.4" />
              </svg>
            </div>
            <div style="flex: 1; min-width: 0">
              <div style="display: flex; align-items: center; gap: 6px">
                <span class="os-provider-name">{{ p.label }}</span>
                <span v-if="selected === p.id" class="os-pill os-pill-accent" style="font-size: 10px">Selected</span>
              </div>
              <div class="os-provider-desc">{{ p.desc }}</div>
            </div>
            <span v-if="selected === p.id" style="color: var(--accent)">
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 8.5L6.5 12 13 4.5" />
              </svg>
            </span>
          </button>
        </div>

        <h3 class="os-h3" style="margin-bottom: 10px">Cloud drives</h3>
        <div class="provider-grid">
          <button
            v-for="p in cloud"
            :key="p.id"
            class="os-provider"
            :class="{ selected: selected === p.id }"
            type="button"
            @click="select(p.id)"
          >
            <div class="os-provider-icon" style="color: var(--text-muted)">
              <svg v-if="ICON_BY_KIND[p.id] === 'drive'" width="22" height="22" viewBox="0 0 22 22" fill="none">
                <path d="M8 3l-5.5 9.5h5.5z" fill="currentColor" opacity=".5" />
                <path d="M8 3h6l5.5 9.5h-6z" fill="currentColor" opacity=".75" />
                <path d="M2.5 12.5h11l3 5h-11z" fill="currentColor" />
              </svg>
              <svg v-else-if="ICON_BY_KIND[p.id] === 'nas'" width="22" height="22" viewBox="0 0 22 22" fill="none">
                <rect x="2.5" y="4.5" width="17" height="5.5" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.4" />
                <rect x="2.5" y="12" width="17" height="5.5" rx="1.2" fill="none" stroke="currentColor" stroke-width="1.4" />
                <circle cx="6" cy="7.25" r=".8" fill="currentColor" />
                <circle cx="6" cy="14.75" r=".8" fill="currentColor" />
                <path d="M9 7.25h7M9 14.75h7" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
              </svg>
            </div>
            <div style="flex: 1; min-width: 0">
              <div style="display: flex; align-items: center; gap: 6px">
                <span class="os-provider-name">{{ p.label }}</span>
              </div>
              <div class="os-provider-desc">{{ p.desc }}</div>
            </div>
            <span v-if="selected === p.id" style="color: var(--accent)">
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 8.5L6.5 12 13 4.5" />
              </svg>
            </span>
          </button>
        </div>

        <div class="os-card" style="background: var(--bg-sunk); display: flex; gap: 12px; align-items: flex-start">
          <span style="color: var(--text-faint); margin-top: 1px">
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
              <rect x="3" y="7" width="10" height="7" rx="1.5" />
              <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
            </svg>
          </span>
          <div>
            <div style="font-weight: 600; font-size: 12.5px">End-to-end encryption (optional)</div>
            <div class="os-faint" style="font-size: 11.5px; margin-top: 2px">
              Profiles can be encrypted with a passphrase before upload. You can enable this on the next step.
            </div>
          </div>
        </div>
      </div>

      <div class="os-footer">
        <button class="os-btn" type="button" @click="router.push('/')">Back</button>
        <button class="os-btn os-btn-primary" type="button" :disabled="!canContinue" :style="{ opacity: canContinue ? 1 : 0.5 }" @click="onContinue">
          Continue
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 8h10M9 4l4 4-4 4" />
          </svg>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.provider-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-bottom: 22px;
}
.os-provider {
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.os-provider:focus-visible {
  outline: none;
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
</style>
