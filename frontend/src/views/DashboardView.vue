<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  clearOnboardingDraft,
  getOnboardingDraft,
  type OnboardingDraft,
} from '../ipc'

const router = useRouter()
const draft = ref<OnboardingDraft | null>(null)

const repo = computed(() => {
  const c = draft.value?.config
  if (c && c.kind === 'github') return c.repo
  return null
})

const autoSync = computed(() => draft.value?.auto_sync ?? null)

onMounted(async () => {
  try {
    draft.value = await getOnboardingDraft()
  } catch {
    /* ignore */
  }
})

async function resetSetup() {
  await clearOnboardingDraft()
  router.push('/')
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
      </div>
      <div class="os-titlebar-controls">
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
      </div>
    </div>

    <div class="os-main">
      <div class="os-content" style="padding: 60px; text-align: center">
        <div class="success-icon">
          <svg width="32" height="32" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M3 8.5L6.5 12 13 4.5" />
          </svg>
        </div>
        <h1 class="os-h1" style="margin-bottom: 6px">You're all set</h1>
        <p v-if="repo" class="os-muted" style="margin: 0; font-size: 13px">
          Backing up to <span class="os-mono">{{ repo }}</span> ·
          {{ autoSync ? 'auto-syncing in the background' : 'manual sync' }}
        </p>
        <p v-else class="os-muted" style="margin: 0; font-size: 13px">
          The dashboard will live here. The next phase will wire push / pull / history into this surface.
        </p>

        <button class="os-btn" type="button" style="margin-top: 32px" @click="resetSetup">
          Start over
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.success-icon {
  width: 64px;
  height: 64px;
  border-radius: 16px;
  background: var(--ok-soft);
  color: var(--ok);
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0 auto 24px;
}
</style>
