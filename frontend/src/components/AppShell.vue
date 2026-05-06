<script setup lang="ts">
defineProps<{
  subtitle?: string
  showSidebar?: boolean
}>()
</script>

<template>
  <div class="os-window os-light" style="height: 100vh">
    <div class="os-titlebar">
      <div class="os-titlebar-title">
        <span class="os-logo" style="color: var(--accent)">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none">
            <path
              d="M4 14c0-5 4-9 9-9 1 0 2 .15 3 .5-3 1-5 4-5 7 0 1 .2 1.8.5 2.5C9 16 6.5 15.5 4 14z"
              fill="currentColor"
              opacity=".9"
            />
            <circle cx="14.5" cy="9.5" r="1" fill="var(--bg)" />
            <path
              d="M3 18c3 1.5 7 1.5 10 0s7-1.5 10 0"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              fill="none"
              opacity=".6"
            />
          </svg>
        </span>
        <span>OrcaSync</span>
        <span v-if="subtitle" style="color: var(--text-faint)">— {{ subtitle }}</span>
      </div>
      <div class="os-titlebar-controls">
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
        <button class="os-tb-btn" />
      </div>
    </div>

    <div v-if="showSidebar" class="os-body">
      <slot name="sidebar" />
      <div class="os-main">
        <slot />
      </div>
    </div>
    <div v-else class="os-main">
      <slot />
    </div>
  </div>
</template>
