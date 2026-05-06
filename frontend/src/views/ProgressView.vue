<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'

const router = useRouter()
const route = useRoute()

const direction = computed<'upload' | 'download'>(() =>
  route.query.dir === 'download' ? 'download' : 'upload',
)
const verb = computed(() => (direction.value === 'upload' ? 'Uploading' : 'Downloading'))

const total = 142
const done = ref(0)
const progress = computed(() => Math.round((done.value / total) * 100))

interface Step {
  key: string
  label: string
  state: 'done' | 'current' | 'pending'
}
const steps = ref<Step[]>([
  { key: 'auth', label: 'Authenticated with GitHub', state: 'done' },
  { key: 'snap', label: direction.value === 'upload' ? 'Snapshot of remote saved' : 'Snapshot of local saved', state: 'done' },
  { key: 'pack', label: direction.value === 'upload' ? 'Packed local files' : 'Fetched remote files', state: 'done' },
  { key: 'xfer', label: direction.value === 'upload' ? 'Uploading to remote…' : 'Writing to local folder…', state: 'current' },
  { key: 'verify', label: 'Verify and finalize', state: 'pending' },
])

let timer: ReturnType<typeof setInterval> | null = null

onMounted(() => {
  timer = setInterval(() => {
    if (done.value < total) {
      done.value = Math.min(total, done.value + Math.ceil(total / 25))
    }
    if (done.value >= total) {
      const xfer = steps.value.find((s) => s.key === 'xfer')!
      const verify = steps.value.find((s) => s.key === 'verify')!
      xfer.state = 'done'
      xfer.label = direction.value === 'upload' ? 'Uploaded to remote' : 'Wrote to local folder'
      verify.state = 'done'
      if (timer) clearInterval(timer)
      setTimeout(() => router.push('/sync'), 800)
    }
  }, 250)
})
onUnmounted(() => {
  if (timer) clearInterval(timer)
})

const dashOffset = computed(() => {
  const c = 226
  return c - (c * progress.value) / 100
})
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <div class="os-toolbar-title">{{ verb }}…</div>
      <span class="os-toolbar-sub">·</span>
      <span class="os-toolbar-sub">orcaslicer-cfg</span>
      <div style="flex: 1" />
      <button class="os-btn" type="button" @click="router.push('/sync')">Cancel</button>
    </div>

    <div class="os-content centered">
      <div class="ring-wrap">
        <div class="ring-icon">
          <svg width="28" height="28" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
            <path v-if="direction === 'upload'" d="M8 14V5M4 9l4-4 4 4M2 2h12" />
            <path v-else d="M8 2v9M4 7l4 4 4-4M2 14h12" />
          </svg>
        </div>
        <svg width="80" height="80" viewBox="0 0 80 80" class="ring-svg">
          <circle cx="40" cy="40" r="36" fill="none" stroke="var(--accent-soft)" stroke-width="3" />
          <circle
            cx="40"
            cy="40"
            r="36"
            fill="none"
            stroke="var(--accent)"
            stroke-width="3"
            stroke-dasharray="226"
            :stroke-dashoffset="dashOffset"
            stroke-linecap="round"
            transform="rotate(-90 40 40)"
          />
        </svg>
      </div>

      <div style="text-align: center">
        <div class="os-h1" style="margin-bottom: 4px">{{ verb }} {{ done }} of {{ total }} files</div>
        <div class="os-muted" style="font-size: 12.5px">{{ Math.max(0, Math.round(((total - done) / total) * 20)) }} seconds remaining</div>
      </div>

      <div style="width: 100%; max-width: 360px">
        <div class="os-progress"><div class="os-progress-fill" :style="{ width: progress + '%' }" /></div>
        <div class="bar-row">
          <span class="os-faint os-mono">filaments/polymide-pa6cf-0.6.json</span>
          <span class="os-mono">{{ progress }}%</span>
        </div>
      </div>

      <div class="os-card step-card">
        <div class="os-list">
          <div v-for="s in steps" :key="s.key" class="os-list-row" style="padding: 8px 12px">
            <span class="step-mark">
              <svg v-if="s.state === 'done'" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="var(--ok)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 8.5L6.5 12 13 4.5" />
              </svg>
              <span v-else-if="s.state === 'current'" class="os-dot os-dot-accent step-pulse" />
              <span v-else class="os-dot" />
            </span>
            <span class="step-text" :class="s.state">{{ s.label }}</span>
          </div>
        </div>
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.centered {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 18px;
  padding: 40px 22px;
}
.ring-wrap {
  width: 64px;
  height: 64px;
  border-radius: 16px;
  background: var(--accent-soft);
  color: var(--accent);
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
}
.ring-svg {
  position: absolute;
  inset: -8px;
}
.bar-row {
  display: flex;
  justify-content: space-between;
  margin-top: 8px;
  font-size: 11.5px;
}
.step-card {
  width: 100%;
  max-width: 360px;
  padding: 0;
  margin-top: 8px;
}
.step-mark {
  width: 16px;
  height: 16px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.step-pulse {
  animation: os-pulse 1.4s infinite;
}
.step-text {
  flex: 1;
  font-size: 12px;
  color: var(--text-muted);
}
.step-text.current {
  color: var(--text);
}
.step-text.pending {
  color: var(--text-faint);
}
@keyframes os-pulse {
  0%,
  100% {
    opacity: 1;
  }
  50% {
    opacity: 0.3;
  }
}
</style>
