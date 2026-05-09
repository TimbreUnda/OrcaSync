<script setup lang="ts">
defineProps<{
  showSidebar?: boolean
}>()
</script>

<template>
  <div class="os-window os-light" style="height: 100vh">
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
