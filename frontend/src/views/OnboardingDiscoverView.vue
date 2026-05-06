<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  githubFetchUser,
  githubListRepos,
  setOnboardingConfig,
  type GitHubRepo,
  type GitHubUser,
} from '../ipc'

const router = useRouter()

const steps = ['Provider', 'Sign in', 'Storage', 'Confirm']
const currentStep = 2

const user = ref<GitHubUser | null>(null)
const repos = ref<GitHubRepo[]>([])
const loading = ref(true)
const errorMessage = ref('')
const filter = ref('')
const selectedFullName = ref<string | null>(null)
const showAll = ref(false)

const backupCount = computed(() => repos.value.filter((r) => r.is_backup).length)

const filtered = computed(() => {
  const q = filter.value.trim().toLowerCase()
  let list = showAll.value ? repos.value : repos.value.filter((r) => r.is_backup)
  if (q) {
    list = list.filter(
      (r) =>
        r.name.toLowerCase().includes(q) ||
        (r.description ?? '').toLowerCase().includes(q),
    )
  }
  return list
})

const selected = computed(() =>
  repos.value.find((r) => r.full_name === selectedFullName.value) ?? null,
)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    const [u, list] = await Promise.all([githubFetchUser(), githubListRepos()])
    user.value = u
    repos.value = list
    // Default selection: first repo from whatever list the user is currently
    // looking at — prefer backup-tagged repos if any exist.
    const visible = list.filter((r) => r.is_backup)
    const pool = visible.length > 0 ? visible : list
    if (pool.length > 0 && !selectedFullName.value) {
      selectedFullName.value = pool[0].full_name
    }
    // If no marked repos, drop straight into "show all" so the user isn't
    // staring at an empty list with no obvious next step.
    if (visible.length === 0) showAll.value = true
  } catch (e: unknown) {
    errorMessage.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

function relTime(iso: string | null): string {
  if (!iso) return ''
  const t = Date.parse(iso)
  if (Number.isNaN(t)) return ''
  const diffMs = Date.now() - t
  const sec = Math.floor(diffMs / 1000)
  const min = Math.floor(sec / 60)
  const hr = Math.floor(min / 60)
  const day = Math.floor(hr / 24)
  if (sec < 60) return 'just now'
  if (min < 60) return `${min} min ago`
  if (hr < 24) return `${hr}h ago`
  if (day < 30) return `${day}d ago`
  return new Date(t).toLocaleDateString()
}

function fmtSizeKB(kb: number): string {
  if (kb < 1024) return `${kb} KB`
  return `${(kb / 1024).toFixed(1)} MB`
}

function onBack() {
  router.push('/auth/github')
}

async function onContinue() {
  if (!selected.value) return
  await setOnboardingConfig({
    kind: 'github',
    repo: selected.value.full_name,
    branch: selected.value.default_branch,
    auth_ref: 'github-default',
  })
  router.push('/onboarding/confirm')
}

function onCreateNew() {
  // TODO: Create-new view comes in a follow-up.
  // eslint-disable-next-line no-console
  console.log('create new requested')
}

onMounted(load)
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

      <div class="os-content" style="padding: 24px 32px">
        <div class="header-row">
          <div>
            <h2 class="os-h1" style="margin-bottom: 4px">Pick a backup to use</h2>
            <p class="os-muted" style="margin: 0; font-size: 12.5px">
              <template v-if="loading">Looking on <span class="os-mono">github.com</span>…</template>
              <template v-else-if="errorMessage">Couldn't reach GitHub — see below.</template>
              <template v-else-if="user && showAll">
                Showing all <b>{{ repos.length }} repositor{{ repos.length === 1 ? 'y' : 'ies' }}</b>
                on <span class="os-mono">github.com/{{ user.login }}</span>.
              </template>
              <template v-else-if="user && backupCount > 0">
                Found <b>{{ backupCount }} repositor{{ backupCount === 1 ? 'y' : 'ies' }}</b>
                tagged <span class="os-mono">orcasync</span> on
                <span class="os-mono">github.com/{{ user.login }}</span>.
              </template>
              <template v-else-if="user">
                No repositories tagged <span class="os-mono">orcasync</span> found on
                <span class="os-mono">github.com/{{ user.login }}</span>.
              </template>
            </p>
          </div>
          <div style="display: flex; gap: 8px; align-items: center">
            <label class="show-all" :class="{ active: showAll }">
              <input v-model="showAll" type="checkbox" />
              Show all repos
            </label>
            <input v-model="filter" class="os-input" placeholder="Filter…" style="width: 180px" />
            <button class="os-btn" type="button" :disabled="loading" @click="load">
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                <path d="M14 8a6 6 0 1 1-1.76-4.24M14 3v3h-3" />
              </svg>
              Rescan
            </button>
          </div>
        </div>

        <div v-if="errorMessage" class="os-card error-banner">
          <span class="os-dot os-dot-err" />
          <span>{{ errorMessage }}</span>
          <button class="os-btn os-btn-ghost" type="button" style="margin-left: auto" @click="load">Retry</button>
        </div>

        <div v-else class="os-card" style="padding: 0; margin-bottom: 14px; max-height: 360px; overflow-y: auto">
          <div v-if="loading" class="empty-row">Loading…</div>
          <div v-else-if="filtered.length === 0" class="empty-row">
            <template v-if="repos.length === 0">No repositories on this account yet.</template>
            <template v-else-if="!showAll && backupCount === 0">
              <div style="margin-bottom: 8px">
                None of your repositories are tagged for OrcaSync yet.
              </div>
              <div class="os-faint" style="font-size: 11.5px; line-height: 1.6">
                Add the topic <span class="os-mono">orcasync</span> on a repo's
                "About" panel — or include <span class="os-mono">{{ '[orcasync]' }}</span>
                in its description — and it'll show up here.
              </div>
            </template>
            <template v-else>No repositories match "{{ filter }}".</template>
          </div>
          <div v-else class="os-list">
            <button
              v-for="r in filtered"
              :key="r.full_name"
              type="button"
              class="repo-row"
              :class="{ selected: selectedFullName === r.full_name }"
              @click="selectedFullName = r.full_name"
            >
              <span class="radio" :class="{ on: selectedFullName === r.full_name }" />
              <div style="flex: 1; min-width: 0">
                <div class="repo-title-row">
                  <span class="os-mono repo-name">{{ r.name }}</span>
                  <span v-if="r.is_backup" class="os-pill os-pill-ok">
                    <span class="os-dot os-dot-ok" /> orcasync
                  </span>
                  <span v-if="r.private" class="os-pill" style="font-size: 10px">private</span>
                </div>
                <div class="os-faint repo-desc">{{ r.description || r.full_name }}</div>
              </div>
              <div class="repo-meta os-mono os-muted">
                <div>{{ fmtSizeKB(r.size) }} · {{ r.default_branch }}</div>
                <div class="os-faint" style="font-size: 10.5px; margin-top: 2px">
                  updated {{ relTime(r.pushed_at || r.updated_at) }}
                </div>
              </div>
            </button>
          </div>
        </div>

        <button class="os-btn create-new" type="button" @click="onCreateNew">
          <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 3v10M3 8h10" />
          </svg>
          Create a new backup instead
        </button>
      </div>

      <div class="os-footer">
        <div class="os-footer-left">
          <template v-if="user">
            Signed in as <b class="os-mono" style="color: var(--text)">{{ user.login }}</b>
          </template>
        </div>
        <div style="display: flex; gap: 8px">
          <button class="os-btn" type="button" @click="onBack">Back</button>
          <button
            class="os-btn os-btn-primary"
            type="button"
            :disabled="!selected"
            :style="{ opacity: selected ? 1 : 0.5 }"
            @click="onContinue"
          >
            <template v-if="selected">Use {{ selected.name }}</template>
            <template v-else>Continue</template>
            <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 8h10M9 4l4 4-4 4" />
            </svg>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  margin-bottom: 16px;
  gap: 16px;
}
.error-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 14px;
  background: var(--err-soft);
  border-color: transparent;
  font-size: 12.5px;
}
.empty-row {
  padding: 28px 16px;
  text-align: center;
  color: var(--text-muted);
  font-size: 12.5px;
}
.repo-row {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  width: 100%;
  padding: 14px 16px;
  background: transparent;
  border: none;
  border-left: 2px solid transparent;
  border-bottom: 1px solid var(--line);
  text-align: left;
  cursor: pointer;
  font: inherit;
  color: inherit;
}
.repo-row:last-child {
  border-bottom: none;
}
.repo-row:hover {
  background: var(--bg-hover);
}
.repo-row.selected {
  background: color-mix(in oklch, var(--accent-soft) 35%, transparent);
  border-left-color: var(--accent);
}
.repo-row:focus-visible {
  outline: none;
  box-shadow: inset 0 0 0 2px var(--accent-soft);
}
.radio {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  border: 1.5px solid var(--line-strong);
  flex: 0 0 18px;
  margin-top: 1px;
}
.radio.on {
  border: 5px solid var(--accent);
}
.repo-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.repo-name {
  font-weight: 600;
  font-size: 13px;
}
.repo-desc {
  font-size: 11.5px;
  margin-top: 3px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.repo-meta {
  font-size: 11px;
  text-align: right;
  flex: 0 0 auto;
  white-space: nowrap;
}
.create-new {
  width: 100%;
  justify-content: center;
  height: 38px;
  border-style: dashed;
}
.os-footer-left {
  flex: 1;
  font-size: 12px;
  color: var(--text-muted);
}
.show-all {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text-muted);
  cursor: pointer;
  user-select: none;
}
.show-all input {
  margin: 0;
  accent-color: var(--accent);
}
.show-all.active {
  color: var(--text);
}
</style>
