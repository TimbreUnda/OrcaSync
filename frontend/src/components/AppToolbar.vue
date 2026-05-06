<script setup lang="ts">
defineProps<{
  title: string
  sub?: string
}>()
</script>

<template>
  <div class="os-toolbar">
    <div style="flex: 1; min-width: 0">
      <div class="os-toolbar-title">{{ title }}</div>
      <div v-if="sub" class="os-toolbar-sub">{{ sub }}</div>
    </div>
    <div class="toolbar-actions">
      <slot name="actions" />
    </div>
  </div>
</template>

<style scoped>
.os-toolbar {
  display: flex;
  align-items: center;
}
.toolbar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
