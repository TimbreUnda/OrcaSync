<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { defaultProfileDir, greet } from '../ipc'

const profileDir = ref<string>('')
const greeting = ref<string>('')

onMounted(async () => {
  try {
    profileDir.value = await defaultProfileDir()
    greeting.value = await greet('OrcaSync')
  } catch (e) {
    profileDir.value = `error: ${String(e)}`
  }
})
</script>

<template>
  <section>
    <h2>Dashboard</h2>
    <p>{{ greeting }}</p>
    <p><strong>OrcaSlicer profile dir:</strong> <code>{{ profileDir }}</code></p>
  </section>
</template>
