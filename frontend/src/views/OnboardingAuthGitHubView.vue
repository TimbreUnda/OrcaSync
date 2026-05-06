<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { openUrl } from '@tauri-apps/plugin-opener'
import {
  githubBeginDeviceFlow,
  githubPollDeviceFlow,
  type DeviceCodeStart,
} from '../ipc'

type Phase = 'starting' | 'awaiting' | 'authorized' | 'expired' | 'denied' | 'error'

const router = useRouter()
const phase = ref<Phase>('starting')
const errorMessage = ref<string>('')
const start = ref<DeviceCodeStart | null>(null)
const codeCopied = ref(false)

const steps = ['Choose storage', 'Authenticate', 'Pick backup']
const currentStep = 1

let pollTimer: ReturnType<typeof setTimeout> | null = null
let cancelled = false

async function begin() {
  phase.value = 'starting'
  errorMessage.value = ''
  try {
    const s = await githubBeginDeviceFlow()
    start.value = s
    phase.value = 'awaiting'
    // Open the prefilled verification URL — user just clicks Authorize.
    try {
      await openUrl(s.verification_uri_complete)
    } catch {
      // If we can't open the browser, the screen still shows the code so the
      // user can copy it manually.
    }
    schedulePoll(s.interval)
  } catch (e: unknown) {
    phase.value = 'error'
    errorMessage.value = e instanceof Error ? e.message : String(e)
  }
}

function schedulePoll(intervalSec: number) {
  if (cancelled) return
  pollTimer = setTimeout(() => {
    void pollOnce(intervalSec)
  }, intervalSec * 1000)
}

async function pollOnce(intervalSec: number) {
  if (cancelled || !start.value) return
  try {
    const result = await githubPollDeviceFlow(start.value.device_code)
    if (cancelled) return
    switch (result.status) {
      case 'authorized':
        phase.value = 'authorized'
        // Brief flourish on the success state, then advance.
        setTimeout(() => router.push('/onboarding/discover'), 800)
        return
      case 'pending':
        schedulePoll(intervalSec)
        return
      case 'slow_down':
        schedulePoll(result.interval)
        return
      case 'expired':
        phase.value = 'expired'
        return
      case 'denied':
        phase.value = 'denied'
        return
    }
  } catch (e: unknown) {
    phase.value = 'error'
    errorMessage.value = e instanceof Error ? e.message : String(e)
  }
}

async function copyCode() {
  if (!start.value) return
  try {
    await navigator.clipboard.writeText(start.value.user_code)
    codeCopied.value = true
    setTimeout(() => (codeCopied.value = false), 1500)
  } catch {
    // Clipboard may be unavailable — silently ignore.
  }
}

async function reopenBrowser() {
  if (!start.value) return
  try {
    await openUrl(start.value.verification_uri_complete)
  } catch {
    /* ignore */
  }
}

function onBack() {
  router.push('/')
}

onMounted(() => {
  void begin()
})

onBeforeUnmount(() => {
  cancelled = true
  if (pollTimer) clearTimeout(pollTimer)
})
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

      <div class="os-content auth-center">
        <div class="auth-icon">
          <svg width="26" height="26" viewBox="0 0 22 22" fill="none">
            <rect x="2" y="2" width="18" height="18" rx="4" fill="currentColor" opacity=".15" />
            <path d="M11 5.5c-3 0-5.5 2.5-5.5 5.5 0 2.5 1.6 4.6 3.8 5.3.3.06.4-.13.4-.28v-1c-1.5.3-1.9-.7-1.9-.7-.25-.6-.6-.8-.6-.8-.5-.3.04-.3.04-.3.55.04.85.6.85.6.5.85 1.3.6 1.6.45.05-.36.2-.6.36-.74-1.2-.14-2.45-.6-2.45-2.65 0-.6.2-1.1.55-1.5-.06-.14-.24-.7.05-1.45 0 0 .45-.14 1.5.55a5 5 0 0 1 1.36-.18c.46.002.93.06 1.36.18 1.05-.7 1.5-.55 1.5-.55.3.75.11 1.31.05 1.45.34.4.55.9.55 1.5 0 2.05-1.25 2.5-2.45 2.65.2.17.38.5.38 1.02v1.5c0 .15.1.34.4.28a5.5 5.5 0 0 0 3.8-5.3C16.5 8 14 5.5 11 5.5z" fill="currentColor" />
          </svg>
        </div>

        <h2 class="os-h1" style="margin-bottom: 6px">Sign in to GitHub</h2>
        <p class="os-muted" style="font-size: 12.5px; max-width: 360px; margin: 0 0 22px">
          We'll open your browser. Once you authorize OrcaSync, this window will continue automatically.
        </p>

        <div class="os-card permissions-card">
          <div class="os-h3" style="margin-bottom: 10px">Permissions requested</div>
          <div style="display: flex; flex-direction: column; gap: 8px">
            <div class="perm-row">
              <span class="perm-check">
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M3 8.5L6.5 12 13 4.5" />
                </svg>
              </span>
              <div>
                <div style="font-size: 12.5px">Read & write to one repository of your choice</div>
                <div class="os-mono os-faint" style="font-size: 11px">repo</div>
              </div>
            </div>
            <div class="perm-row">
              <span class="perm-check">
                <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M3 8.5L6.5 12 13 4.5" />
                </svg>
              </span>
              <div>
                <div style="font-size: 12.5px">Read your public profile</div>
                <div class="os-mono os-faint" style="font-size: 11px">read:user</div>
              </div>
            </div>
          </div>
        </div>

        <button
          class="os-btn os-btn-primary os-btn-lg"
          style="min-width: 220px; justify-content: center"
          :disabled="phase === 'starting'"
          @click="reopenBrowser"
        >
          Authorize in browser
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M6 3H3v10h10v-3M9 3h4v4M8 8l5-5" />
          </svg>
        </button>

        <div v-if="start && phase === 'awaiting'" class="user-code-row">
          <span class="os-faint" style="font-size: 11.5px">Verification code</span>
          <button type="button" class="user-code os-mono" @click="copyCode" :title="codeCopied ? 'Copied' : 'Click to copy'">
            {{ start.user_code }}
          </button>
          <span v-if="codeCopied" class="os-pill os-pill-ok" style="font-size: 10px">Copied</span>
        </div>

        <div class="status-row">
          <template v-if="phase === 'starting'">
            <span class="os-dot os-dot-warn pulse" />
            <span class="os-muted">Requesting code…</span>
          </template>
          <template v-else-if="phase === 'awaiting'">
            <span class="os-dot os-dot-warn pulse" />
            <span class="os-muted">Waiting for browser…</span>
            <button class="os-btn os-btn-ghost" style="font-size: 11.5px; height: 24px; padding: 0 8px" @click="reopenBrowser">
              Re-open browser
            </button>
          </template>
          <template v-else-if="phase === 'authorized'">
            <span class="os-dot os-dot-ok" />
            <span class="os-muted">Authorized — continuing…</span>
          </template>
          <template v-else-if="phase === 'expired'">
            <span class="os-dot os-dot-err" />
            <span class="os-muted">Code expired.</span>
            <button class="os-btn os-btn-ghost" style="font-size: 11.5px; height: 24px; padding: 0 8px" @click="begin">
              Start over
            </button>
          </template>
          <template v-else-if="phase === 'denied'">
            <span class="os-dot os-dot-err" />
            <span class="os-muted">Access was denied.</span>
            <button class="os-btn os-btn-ghost" style="font-size: 11.5px; height: 24px; padding: 0 8px" @click="begin">
              Try again
            </button>
          </template>
          <template v-else-if="phase === 'error'">
            <span class="os-dot os-dot-err" />
            <span class="os-muted">{{ errorMessage || 'Something went wrong.' }}</span>
            <button class="os-btn os-btn-ghost" style="font-size: 11.5px; height: 24px; padding: 0 8px" @click="begin">
              Retry
            </button>
          </template>
        </div>
      </div>

      <div class="os-footer">
        <button class="os-btn" type="button" @click="onBack">Back</button>
        <button class="os-btn os-btn-primary" type="button" disabled style="opacity: 0.5">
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
.auth-center {
  padding: 32px 60px;
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}
.auth-icon {
  width: 56px;
  height: 56px;
  border-radius: 14px;
  background: var(--bg-sunk);
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-muted);
  margin-bottom: 18px;
}
.permissions-card {
  width: 380px;
  margin-bottom: 18px;
  padding: 14px;
  text-align: left;
}
.perm-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}
.perm-check {
  color: var(--ok);
  margin-top: 1px;
}
.user-code-row {
  margin-top: 16px;
  display: flex;
  align-items: center;
  gap: 10px;
}
.user-code {
  font-size: 18px;
  letter-spacing: 0.2em;
  font-weight: 600;
  padding: 6px 14px;
  border-radius: 6px;
  border: 1px solid var(--line);
  background: var(--bg-elev);
  color: var(--text);
  cursor: pointer;
}
.user-code:hover {
  border-color: var(--accent);
}
.status-row {
  margin-top: 22px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.pulse {
  animation: os-pulse 1.4s ease-in-out infinite;
}
@keyframes os-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.35; }
}
</style>
