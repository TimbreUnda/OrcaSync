<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { defaultProfileDir } from '../ipc'
import AppShell from '../components/AppShell.vue'

const router = useRouter()
const profileDir = ref<string | null>(null)

onMounted(async () => {
  try {
    profileDir.value = await defaultProfileDir()
  } catch {
    /* not in tauri */
  }
})

function start() {
  router.push('/onboarding/providers')
}

const features = [
  ['Pick any storage', 'Git, GitHub, Google Drive or a folder'],
  ['Two buttons, one decision', 'Upload your local copy, or download the remote one'],
  ['Always reversible', 'Every sync is timestamped and restorable'],
]
</script>

<template>
  <AppShell subtitle="Setup">
    <div class="welcome-content">
      <div class="hero-icon">
        <svg width="36" height="36" viewBox="0 0 24 24" fill="none">
          <path
            d="M4 14c0-5 4-9 9-9 1 0 2 .15 3 .5-3 1-5 4-5 7 0 1 .2 1.8.5 2.5C9 16 6.5 15.5 4 14z"
            fill="currentColor"
            opacity=".9"
          />
          <circle cx="14.5" cy="9.5" r="1.4" fill="var(--bg)" />
          <path
            d="M3 18c3 1.5 7 1.5 10 0s7-1.5 10 0"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            fill="none"
            opacity=".6"
          />
        </svg>
      </div>
      <h1 class="os-h1" style="margin-bottom: 8px">Welcome to OrcaSync</h1>
      <p class="os-muted lead">
        Keep your OrcaSlicer printers, filaments and process presets backed up — and in sync across
        the machines you slice on.
      </p>

      <div class="features">
        <div v-for="[title, desc] in features" :key="title" class="feature">
          <span class="feature-icon">
            <svg
              width="14"
              height="14"
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M3 8.5L6.5 12 13 4.5" />
            </svg>
          </span>
          <div>
            <div class="feature-title">{{ title }}</div>
            <div class="os-faint feature-desc">{{ desc }}</div>
          </div>
        </div>
      </div>

      <button class="os-btn os-btn-primary os-btn-lg cta" type="button" @click="start">
        Get started
        <svg
          width="14"
          height="14"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M3 8h10M9 4l4 4-4 4" />
        </svg>
      </button>
      <div v-if="profileDir" class="os-faint detected">
        OrcaSlicer detected at <span class="os-mono">{{ profileDir }}</span>
      </div>
      <div v-else class="os-faint detected">
        OrcaSlicer profile folder will be detected after setup.
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.welcome-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  padding: 40px 60px;
}
.hero-icon {
  width: 64px;
  height: 64px;
  border-radius: 16px;
  background: var(--accent-soft);
  color: var(--accent);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 24px;
}
.lead {
  max-width: 380px;
  font-size: 13px;
  line-height: 1.55;
  margin: 0 0 28px;
}
.features {
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 320px;
  margin-bottom: 28px;
  text-align: left;
}
.feature {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.feature-icon {
  color: var(--accent);
  margin-top: 2px;
}
.feature-title {
  font-weight: 600;
  font-size: 12.5px;
}
.feature-desc {
  font-size: 11.5px;
}
.cta {
  min-width: 180px;
  justify-content: center;
}
.detected {
  font-size: 11px;
  margin-top: 14px;
}
</style>
