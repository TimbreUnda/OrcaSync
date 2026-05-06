<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  githubFetchUser,
  scanLocalManifest,
  setOnboardingConfig,
  type GitHubUser,
  type Manifest,
} from '../ipc'
import AppShell from '../components/AppShell.vue'

const router = useRouter()
const user = ref<GitHubUser | null>(null)
const manifest = ref<Manifest | null>(null)
const repoName = ref('orcaslicer-cfg')
const description = ref('My OrcaSlicer printer & filament profiles')
const visibility = ref<'private' | 'public'>('private')
const submitting = ref(false)
const error = ref('')

onMounted(async () => {
  try {
    const [u, m] = await Promise.all([
      githubFetchUser().catch(() => null),
      scanLocalManifest().catch(() => null),
    ])
    user.value = u
    manifest.value = m
  } catch {
    /* not in tauri */
  }
})

const owner = computed(() => user.value?.login ?? 'maker')
const counts = computed(() => {
  const m = { printer: 0, filament: 0, process: 0 }
  for (const e of manifest.value?.entries ?? []) m[e.kind]++
  return m
})
const total = computed(() => manifest.value?.entries.length ?? 0)

const steps = [
  { n: 1, label: 'Choose storage', done: true },
  { n: 2, label: 'Authenticate', done: true },
  { n: 3, label: 'Pick backup', done: false, current: true },
]

async function onCreate() {
  if (!repoName.value.trim()) return
  submitting.value = true
  error.value = ''
  try {
    const fullName = `${owner.value}/${repoName.value.trim()}`
    await setOnboardingConfig({
      kind: 'github',
      repo: fullName,
      branch: 'main',
      auth_ref: 'github-default',
    })
    router.push('/onboarding/confirm')
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <AppShell subtitle="Setup">
    <div class="os-steps">
      <div
        v-for="s in steps"
        :key="s.n"
        class="os-step"
        :class="{ done: s.done, current: s.current }"
      >
        <span class="os-step-num">
          <svg v-if="s.done" width="10" height="10" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 8.5L6.5 12 13 4.5" />
          </svg>
          <template v-else>{{ s.n }}</template>
        </span>
        <span class="os-step-label">{{ s.label }}</span>
      </div>
    </div>

    <div class="os-content content">
      <h2 class="os-h1" style="margin-bottom: 6px">Create a new backup</h2>
      <p class="os-muted" style="margin-bottom: 22px; font-size: 13px">
        We'll create a new GitHub repository and upload your local profiles into it.
      </p>

      <div v-if="error" class="os-card os-card-tight" style="background: var(--err-soft); margin-bottom: 14px">
        <span class="os-dot os-dot-err" /> <span style="margin-left: 6px">{{ error }}</span>
      </div>

      <div class="form">
        <div>
          <label class="os-label">Repository name</label>
          <div style="display: flex; gap: 6px; align-items: center">
            <span class="os-mono os-faint" style="font-size: 12.5px">github.com/{{ owner }}/</span>
            <input v-model="repoName" class="os-input" style="flex: 1" />
          </div>
        </div>

        <div>
          <label class="os-label">Description (optional)</label>
          <input v-model="description" class="os-input" />
        </div>

        <div>
          <label class="os-label">Visibility</label>
          <div style="display: flex; gap: 8px">
            <button
              type="button"
              class="os-provider visibility-tile"
              :class="{ selected: visibility === 'private' }"
              @click="visibility = 'private'"
            >
              <div class="os-provider-icon vis-icon">
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <rect x="3" y="7" width="10" height="7" rx="1.5" />
                  <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
                </svg>
              </div>
              <div style="flex: 1; min-width: 0">
                <div class="os-provider-name">Private</div>
                <div class="os-provider-desc">Only you</div>
              </div>
            </button>
            <button
              type="button"
              class="os-provider visibility-tile"
              :class="{ selected: visibility === 'public' }"
              @click="visibility = 'public'"
            >
              <div class="os-provider-icon vis-icon">
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <circle cx="8" cy="8" r="6" />
                  <path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12" />
                </svg>
              </div>
              <div style="flex: 1; min-width: 0">
                <div class="os-provider-name">Public</div>
                <div class="os-provider-desc">Anyone can clone</div>
              </div>
            </button>
          </div>
        </div>

        <div class="will-card os-card">
          <div class="will-head">
            <span class="os-muted" style="font-weight: 500">Will upload</span>
            <span class="os-mono os-faint">{{ total }} files</span>
          </div>
          <div style="display: flex; gap: 14px; font-size: 12px">
            <span><span class="os-mono" style="font-weight: 600">{{ counts.printer }}</span> <span class="os-faint">printers</span></span>
            <span><span class="os-mono" style="font-weight: 600">{{ counts.filament }}</span> <span class="os-faint">filaments</span></span>
            <span><span class="os-mono" style="font-weight: 600">{{ counts.process }}</span> <span class="os-faint">processes</span></span>
          </div>
        </div>
      </div>
    </div>

    <div class="os-footer">
      <button class="os-btn os-btn-ghost" type="button" :disabled="submitting" @click="router.back()">Back</button>
      <button
        class="os-btn os-btn-primary"
        type="button"
        :disabled="!repoName.trim() || submitting"
        @click="onCreate"
      >
        <template v-if="submitting">Creating…</template>
        <template v-else>Create &amp; upload</template>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M3 8h10M9 4l4 4-4 4" />
        </svg>
      </button>
    </div>
  </AppShell>
</template>

<style scoped>
.content {
  padding: 28px 60px;
}
.form {
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-width: 480px;
}
.visibility-tile {
  flex: 1;
  padding: 10px;
  cursor: pointer;
  text-align: left;
  font: inherit;
  background: var(--bg-elev);
}
.vis-icon {
  width: 30px;
  height: 30px;
  flex: 0 0 30px;
  color: var(--text);
}
.will-card {
  padding: 12px;
  background: var(--bg-sunk);
  border: none;
}
.will-head {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  margin-bottom: 8px;
}
</style>
