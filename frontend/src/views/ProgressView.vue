<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { cancelSync, PROGRESS_EVENT, type ProgressEvent } from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'

const router = useRouter()
const route = useRoute()

const direction = computed<'upload' | 'download'>(() =>
  route.query.dir === 'download' ? 'download' : 'upload',
)
const isRollback = computed(() => route.query.mode === 'rollback')
const verb = computed(() => {
  if (isRollback.value) return 'Restoring'
  return direction.value === 'upload' ? 'Uploading' : 'Downloading'
})

const done = ref(0)
const total = ref(0)
const currentFile = ref('')
const failed = ref<string | null>(null)
const progress = computed(() =>
  total.value === 0 ? 0 : Math.round((done.value / total.value) * 100),
)

type StepKey = 'auth' | 'pack' | 'xfer' | 'verify'
interface Step {
  key: StepKey
  label: string
  state: 'done' | 'current' | 'pending'
}
const steps = ref<Step[]>([
  { key: 'auth', label: 'Authenticate', state: 'current' },
  {
    key: 'pack',
    label: isRollback.value
      ? 'Read snapshot'
      : direction.value === 'upload'
        ? 'Pack local files'
        : 'Fetch remote files',
    state: 'pending',
  },
  {
    key: 'xfer',
    label: isRollback.value
      ? 'Restore to local folder'
      : direction.value === 'upload'
        ? 'Upload to remote'
        : 'Write to local folder',
    state: 'pending',
  },
  { key: 'verify', label: 'Verify and finalize', state: 'pending' },
])

function advanceTo(key: StepKey) {
  const order: StepKey[] = ['auth', 'pack', 'xfer', 'verify']
  const target = order.indexOf(key)
  for (const s of steps.value) {
    const i = order.indexOf(s.key)
    s.state = i < target ? 'done' : i === target ? 'current' : 'pending'
  }
}

function markAllDone() {
  for (const s of steps.value) s.state = 'done'
}

let unlisten: UnlistenFn | null = null
let redirectTimer: ReturnType<typeof setTimeout> | null = null

onMounted(async () => {
  try {
    unlisten = await listen<ProgressEvent>(PROGRESS_EVENT, (e) => {
      const p = e.payload
      switch (p.step) {
        case 'auth':
          advanceTo('auth')
          break
        case 'pack':
          advanceTo('pack')
          total.value = p.total
          break
        case 'transfer':
          advanceTo('xfer')
          done.value = p.done
          total.value = p.total
          currentFile.value = p.file
          break
        case 'verify':
          advanceTo('verify')
          break
        case 'done':
          markAllDone()
          if (total.value === 0) total.value = done.value
          if (done.value === 0 && total.value > 0) done.value = total.value
          if (!redirectTimer) {
            redirectTimer = setTimeout(() => router.push('/sync'), 800)
          }
          break
        case 'failed':
          failed.value = p.message
          break
      }
    })
  } catch {
    /* not in tauri */
  }
})

onUnmounted(() => {
  if (unlisten) unlisten()
  if (redirectTimer) clearTimeout(redirectTimer)
})

async function onCancel() {
  try {
    await cancelSync()
  } catch {
    /* ignore */
  }
  router.push('/sync')
}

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
      <div style="flex: 1" />
      <button class="os-btn" type="button" @click="onCancel">Cancel</button>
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
        <div class="os-h1" style="margin-bottom: 4px">
          <template v-if="failed">Sync failed</template>
          <template v-else-if="total > 0">{{ verb }} {{ done }} of {{ total }} files</template>
          <template v-else>{{ verb }}…</template>
        </div>
        <div v-if="failed" class="os-muted" style="font-size: 12.5px; max-width: 360px">{{ failed }}</div>
        <div v-else class="os-muted" style="font-size: 12.5px">
          {{ progress < 100 ? `${progress}% complete` : 'Finalizing…' }}
        </div>
      </div>

      <div style="width: 100%; max-width: 360px">
        <div class="os-progress"><div class="os-progress-fill" :style="{ width: progress + '%' }" /></div>
        <div class="bar-row">
          <span class="os-faint os-mono">{{ currentFile || '—' }}</span>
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
