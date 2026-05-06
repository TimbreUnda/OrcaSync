<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { scanLocalManifest, type Manifest, type ManifestEntry } from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'
import AppToolbar from '../components/AppToolbar.vue'

const router = useRouter()
const manifest = ref<Manifest | null>(null)
const filter = ref('')
const activeCategory = ref<'all' | 'printer' | 'filament' | 'process'>('all')

onMounted(async () => {
  try {
    manifest.value = await scanLocalManifest()
  } catch {
    /* not in tauri */
  }
})

const entries = computed(() => manifest.value?.entries ?? [])

const counts = computed(() => {
  const map = { all: 0, printer: 0, filament: 0, process: 0 }
  for (const e of entries.value) {
    map.all++
    map[e.kind]++
  }
  return map
})

const grouped = computed(() => {
  const f = filter.value.trim().toLowerCase()
  const groups: Record<string, ManifestEntry[]> = { Printers: [], Filaments: [], Process: [] }
  const labelByKind = { printer: 'Printers', filament: 'Filaments', process: 'Process' }
  for (const e of entries.value) {
    if (activeCategory.value !== 'all' && e.kind !== activeCategory.value) continue
    if (f && !e.id.toLowerCase().includes(f)) continue
    groups[labelByKind[e.kind]].push(e)
  }
  return groups
})

const totalShown = computed(() =>
  Object.values(grouped.value).reduce((acc, arr) => acc + arr.length, 0),
)

const cats: { id: typeof activeCategory.value; label: string; key: keyof typeof counts.value }[] = [
  { id: 'all', label: 'All presets', key: 'all' },
  { id: 'printer', label: 'Printers', key: 'printer' },
  { id: 'filament', label: 'Filaments', key: 'filament' },
  { id: 'process', label: 'Process', key: 'process' },
]
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <AppToolbar title="Profiles" :sub="`${counts.all} presets · ${counts.all} synced`">
      <template #actions>
        <input v-model="filter" class="os-input" placeholder="Filter presets…" style="width: 220px" />
        <button class="os-btn os-btn-primary" type="button" @click="router.push('/upload')">
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <path d="M8 14V5M4 9l4-4 4 4M2 2h12" />
          </svg>
          Upload
        </button>
      </template>
    </AppToolbar>

    <div class="profiles-body">
      <div class="cat-col">
        <button
          v-for="c in cats"
          :key="c.id"
          class="os-nav-item cat-item"
          :class="{ active: activeCategory === c.id }"
          type="button"
          @click="activeCategory = c.id"
        >
          <span>{{ c.label }}</span>
          <span class="os-faint os-mono" style="font-size: 10.5px">{{ counts[c.key] }}</span>
        </button>

        <div class="divider" />
        <div class="os-sidebar-section" style="padding: 4px 10px">By status</div>
        <div class="os-nav-item cat-item">
          <span style="display: flex; align-items: center; gap: 8px">
            <span class="os-dot os-dot-warn" />Modified
          </span>
          <span class="os-faint os-mono" style="font-size: 10.5px">0</span>
        </div>
        <div class="os-nav-item cat-item">
          <span style="display: flex; align-items: center; gap: 8px">
            <span class="os-dot os-dot-ok" />Added
          </span>
          <span class="os-faint os-mono" style="font-size: 10.5px">0</span>
        </div>
        <div class="os-nav-item cat-item">
          <span style="display: flex; align-items: center; gap: 8px">
            <span class="os-dot os-dot-err" />Removed
          </span>
          <span class="os-faint os-mono" style="font-size: 10.5px">0</span>
        </div>
      </div>

      <div class="list-col">
        <div v-if="totalShown === 0" class="empty">
          <div class="os-faint" style="font-size: 12.5px">
            {{ filter ? 'No presets match your filter.' : 'No presets found in your local OrcaSlicer folder yet.' }}
          </div>
        </div>
        <template v-else>
          <div v-for="(rows, cat) in grouped" :key="cat">
            <div v-if="rows.length" class="cat-header">
              <span>{{ cat }}</span>
              <span class="os-mono" style="margin-left: 8px">{{ rows.length }}</span>
            </div>
            <div
              v-for="entry in rows"
              :key="entry.path"
              class="os-list-row hover"
              style="padding: 10px 18px"
            >
              <span class="os-dot" />
              <div style="flex: 1; min-width: 0">
                <div style="font-size: 12.5px; font-weight: 500">{{ entry.id }}</div>
                <div class="os-faint os-mono path-ellipsis">
                  {{ entry.path }}
                </div>
              </div>
              <span class="os-faint os-mono" style="font-size: 10.5px">{{ entry.content_hash.slice(0, 8) }}</span>
            </div>
          </div>
        </template>
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.profiles-body {
  flex: 1;
  display: flex;
  min-height: 0;
}
.cat-col {
  width: 200px;
  flex: 0 0 200px;
  border-right: 1px solid var(--line);
  background: var(--bg-sunk);
  padding: 12px 8px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.cat-item {
  border: none;
  background: transparent;
  text-align: left;
  font-family: inherit;
  font-size: inherit;
  width: 100%;
  cursor: pointer;
  justify-content: space-between;
}
.divider {
  border-top: 1px solid var(--line);
  margin: 10px 8px;
}
.list-col {
  flex: 1;
  overflow: auto;
}
.cat-header {
  padding: 10px 18px;
  background: var(--bg-sunk);
  border-top: 1px solid var(--line);
  border-bottom: 1px solid var(--line);
  font-size: 11px;
  font-weight: 600;
  color: var(--text-faint);
  text-transform: uppercase;
  letter-spacing: 0.06em;
  display: flex;
  align-items: center;
}
.empty {
  padding: 60px 22px;
  text-align: center;
}
.path-ellipsis {
  font-size: 11px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
