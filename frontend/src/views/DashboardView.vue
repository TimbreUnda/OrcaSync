<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { defaultProfileDir, scanLocalManifest, type Manifest } from '../ipc'

const profileDir = ref<string>('')
const manifest = ref<Manifest | null>(null)
const error = ref<string>('')

async function refresh() {
  error.value = ''
  try {
    profileDir.value = await defaultProfileDir()
    manifest.value = await scanLocalManifest()
  } catch (e) {
    error.value = String(e)
  }
}

onMounted(refresh)
</script>

<template>
  <section>
    <h2>Dashboard</h2>
    <p><strong>OrcaSlicer profile dir:</strong> <code>{{ profileDir }}</code></p>
    <button @click="refresh">Rescan</button>
    <p v-if="error" class="error">{{ error }}</p>
    <p v-if="manifest">
      Found <strong>{{ manifest.entries.length }}</strong> profiles
      ({{ manifest.entries.filter(e => e.kind === 'printer').length }} printer,
       {{ manifest.entries.filter(e => e.kind === 'filament').length }} filament,
       {{ manifest.entries.filter(e => e.kind === 'process').length }} process).
    </p>
  </section>
</template>

<style scoped>
.error { color: #ff7676; }
button { padding: 0.4rem 0.8rem; }
</style>
