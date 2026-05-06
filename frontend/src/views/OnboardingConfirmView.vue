<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  completeOnboarding,
  getOnboardingDraft,
  scanLocalManifest,
  setOnboardingAutoSync,
  type Manifest,
  type OnboardingDraft,
} from '../ipc'

const router = useRouter()

const steps = ['Choose storage', 'Authenticate', 'Pick backup']
const currentStep = 2

const draft = ref<OnboardingDraft | null>(null)
const localManifest = ref<Manifest | null>(null)
const loading = ref(true)
const errorMessage = ref('')
const autoSync = ref(true)
const finishing = ref(false)

const repoFullName = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo
  return null
})

const repoUrl = computed(() =>
  repoFullName.value ? `github.com/${repoFullName.value}` : '',
)

const localCount = computed(() => localManifest.value?.entries.length ?? null)

async function load() {
  loading.value = true
  errorMessage.value = ''
  try {
    const [d, m] = await Promise.all([
      getOnboardingDraft(),
      scanLocalManifest().catch(() => null),
    ])
    draft.value = d
    localManifest.value = m
    if (d.auto_sync !== null) autoSync.value = d.auto_sync
    if (!d.config || d.config.kind !== 'github') {
      errorMessage.value = 'No GitHub backup selected — go back and pick one.'
    }
  } catch (e: unknown) {
    errorMessage.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}

async function onFinish() {
  if (!draft.value?.config) return
  finishing.value = true
  try {
    await setOnboardingAutoSync(autoSync.value)
    await completeOnboarding()
    router.push('/sync')
  } catch (e: unknown) {
    errorMessage.value = e instanceof Error ? e.message : String(e)
  } finally {
    finishing.value = false
  }
}

function onBack() {
  router.push('/onboarding/discover')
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

      <div class="os-content confirm-content">
        <h2 class="os-h1" style="margin-bottom: 6px">Set as primary?</h2>
        <p class="os-muted" style="margin: 0 0 22px; font-size: 12.5px">
          OrcaSync will keep this storage in sync automatically. There's only one primary at a time.
        </p>

        <div v-if="errorMessage" class="os-card error-banner">
          <span class="os-dot os-dot-err" />
          <span>{{ errorMessage }}</span>
        </div>

        <div v-if="repoFullName" class="os-card repo-card">
          <div class="repo-card-head">
            <div class="repo-icon">
              <svg width="22" height="22" viewBox="0 0 22 22" fill="none">
                <rect x="2" y="2" width="18" height="18" rx="4" fill="currentColor" opacity=".15" />
                <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" fill="currentColor" />
              </svg>
            </div>
            <div style="flex: 1; min-width: 0">
              <div style="font-weight: 600; font-size: 13px">{{ repoFullName.split('/')[1] }}</div>
              <div class="os-mono os-faint" style="font-size: 11.5px">{{ repoUrl }}</div>
            </div>
            <span class="os-pill os-pill-ok">
              <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 8.5L6.5 12 13 4.5" />
              </svg>
              Connected
            </span>
          </div>

          <div class="stats-row">
            <div>
              <div class="os-mono stat-num">—</div>
              <div class="os-faint stat-label">remote presets</div>
            </div>
            <div>
              <div class="os-mono stat-num">{{ localCount ?? '—' }}</div>
              <div class="os-faint stat-label">local presets</div>
            </div>
            <div>
              <div class="os-mono stat-num">—</div>
              <div class="os-faint stat-label">last synced</div>
            </div>
          </div>
        </div>

        <div class="os-card warn-card">
          <span class="warn-icon">
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
              <path d="M8 1.5l7 12.5H1z" />
              <path d="M8 6.5v3.5M8 12.2v.1" />
            </svg>
          </span>
          <div>
            <div style="font-weight: 600; font-size: 12.5px">One side will replace the other</div>
            <div style="font-size: 11.5px; margin-top: 2px">
              From the dashboard you can either Upload your local presets to GitHub or Download
              what's already there. There's no automatic merge.
            </div>
          </div>
        </div>

        <div class="choices">
          <label class="choice" :class="{ active: autoSync }">
            <input v-model="autoSync" type="radio" :value="true" />
            <span class="dot" :class="{ on: autoSync }" />
            <div>
              <div style="font-weight: 600; font-size: 12.5px">Set as primary &amp; auto-sync</div>
              <div class="os-faint" style="font-size: 11.5px">
                Watches the OrcaSlicer config folder and syncs in the background.
              </div>
            </div>
          </label>
          <label class="choice" :class="{ active: !autoSync }">
            <input v-model="autoSync" type="radio" :value="false" />
            <span class="dot" :class="{ on: !autoSync }" />
            <div>
              <div style="font-weight: 600; font-size: 12.5px">Connect, but sync manually</div>
              <div class="os-faint" style="font-size: 11.5px">
                Only push or pull when you click the button.
              </div>
            </div>
          </label>
        </div>
      </div>

      <div class="os-footer">
        <button class="os-btn" type="button" :disabled="finishing" @click="onBack">Back</button>
        <button
          class="os-btn os-btn-primary"
          type="button"
          :disabled="!repoFullName || finishing || loading"
          :style="{ opacity: !repoFullName || finishing || loading ? 0.5 : 1 }"
          @click="onFinish"
        >
          <template v-if="finishing">Finishing…</template>
          <template v-else>Finish setup</template>
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 8h10M9 4l4 4-4 4" />
          </svg>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.confirm-content {
  padding: 32px 60px;
  max-width: 560px;
  margin: 0 auto;
  width: 100%;
  box-sizing: border-box;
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
.repo-card {
  padding: 16px;
  margin-bottom: 16px;
}
.repo-card-head {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 12px;
}
.repo-icon {
  width: 36px;
  height: 36px;
  border-radius: 8px;
  background: var(--bg-sunk);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-muted);
}
.stats-row {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 10px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}
.stat-num {
  font-size: 18px;
  font-weight: 600;
}
.stat-label {
  font-size: 11px;
}
.warn-card {
  padding: 14px;
  background: var(--warn-soft);
  border-color: transparent;
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
}
.warn-icon {
  color: var(--warn);
  margin-top: 1px;
  flex: 0 0 14px;
}
.choices {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.choice {
  display: flex;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  cursor: pointer;
  align-items: flex-start;
}
.choice input {
  display: none;
}
.choice.active {
  border-color: var(--accent);
  background: color-mix(in oklch, var(--accent-soft) 50%, transparent);
}
.choice .dot {
  width: 14px;
  height: 14px;
  border-radius: 50%;
  border: 1.5px solid var(--line-strong);
  flex: 0 0 14px;
  margin-top: 2px;
}
.choice .dot.on {
  border: 4px solid var(--accent);
}
</style>
