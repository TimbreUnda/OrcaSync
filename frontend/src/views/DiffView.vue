<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { getProfileDiff, type ProfileDiff, type ProfileKind } from '../ipc'
import AppShell from '../components/AppShell.vue'
import AppSidebar from '../components/AppSidebar.vue'

const props = defineProps<{ kind: string; id: string }>()
const router = useRouter()

const diff = ref<ProfileDiff | null>(null)
const error = ref('')
const loading = ref(true)

const KIND_LABELS: Record<ProfileKind, string> = {
  printer: 'Printer',
  filament: 'Filament',
  process: 'Process',
}

async function load() {
  loading.value = true
  error.value = ''
  diff.value = null
  try {
    diff.value = await getProfileDiff(props.kind as ProfileKind, props.id)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    loading.value = false
  }
}
onMounted(load)
watch(() => [props.kind, props.id], load)

type RowKind = 'add' | 'mod' | 'del' | 'same'
interface Row {
  key: string
  oldVal: unknown
  newVal: unknown
  kind: RowKind
}

function asObject(v: unknown): Record<string, unknown> | null {
  if (v && typeof v === 'object' && !Array.isArray(v)) return v as Record<string, unknown>
  return null
}

const rows = computed<Row[]>(() => {
  if (!diff.value) return []
  const local = asObject(diff.value.local) ?? {}
  const remote = asObject(diff.value.remote) ?? {}
  const keys = new Set<string>([...Object.keys(local), ...Object.keys(remote)])
  const out: Row[] = []
  for (const k of [...keys].sort()) {
    const hasL = k in local
    const hasR = k in remote
    const lv = local[k]
    const rv = remote[k]
    let kind: RowKind = 'same'
    if (hasL && !hasR) kind = 'add'
    else if (!hasL && hasR) kind = 'del'
    else if (JSON.stringify(lv) !== JSON.stringify(rv)) kind = 'mod'
    out.push({ key: k, oldVal: rv, newVal: lv, kind })
  }
  return out
})

const showAll = ref(false)
const visibleRows = computed(() => (showAll.value ? rows.value : rows.value.filter((r) => r.kind !== 'same')))

const counts = computed(() => {
  const c = { add: 0, mod: 0, del: 0 }
  for (const r of rows.value) if (r.kind !== 'same') c[r.kind]++
  return c
})

const headline = computed(() => {
  const d = diff.value
  if (!d) return ''
  if (d.local && !d.remote) return 'New locally · not yet on remote'
  if (!d.local && d.remote) return 'Removed locally · still on remote'
  if (counts.value.add + counts.value.mod + counts.value.del === 0) return 'Identical'
  return `${counts.value.add + counts.value.mod + counts.value.del} keys differ`
})

function renderVal(v: unknown): string {
  if (v === null || v === undefined) return '—'
  if (typeof v === 'string') return v
  return JSON.stringify(v)
}
</script>

<template>
  <AppShell :show-sidebar="true">
    <template #sidebar>
      <AppSidebar />
    </template>

    <div class="os-toolbar">
      <button class="os-btn os-btn-ghost back-btn" type="button" @click="router.back()">← Sync</button>
      <span class="os-toolbar-sub">·</span>
      <div class="os-toolbar-title">{{ id }}</div>
      <span class="os-toolbar-sub os-mono kind-tag">{{ KIND_LABELS[(kind as ProfileKind)] }}</span>
      <div style="flex: 1" />
      <label class="show-toggle os-faint">
        <input v-model="showAll" type="checkbox" />
        Show unchanged
      </label>
    </div>

    <div v-if="loading" class="os-content state">Loading diff…</div>
    <div v-else-if="error" class="os-content state error-state">{{ error }}</div>

    <div v-else class="os-content content">
      <div class="header-card os-card">
        <div class="header-line">
          <span class="os-h2">{{ headline }}</span>
          <span v-if="counts.add" class="os-pill os-pill-ok">{{ counts.add }} added</span>
          <span v-if="counts.mod" class="os-pill os-pill-warn">{{ counts.mod }} modified</span>
          <span v-if="counts.del" class="os-pill os-pill-err">{{ counts.del }} removed</span>
        </div>
        <div class="header-meta os-faint">
          <span>Local <span class="os-mono swatch local-swatch">+</span></span>
          <span>·</span>
          <span>Remote <span class="os-mono swatch remote-swatch">−</span></span>
        </div>
      </div>

      <div class="os-card diff-card">
        <div class="diff-head">
          <span class="os-h3">Key</span>
          <span class="os-h3">Remote</span>
          <span class="os-h3">Local</span>
        </div>
        <div v-if="visibleRows.length === 0" class="diff-empty os-faint">
          {{ showAll ? 'Empty body.' : 'No differences. Toggle "Show unchanged" to inspect everything.' }}
        </div>
        <div
          v-for="r in visibleRows"
          :key="r.key"
          class="diff-row"
          :class="`diff-row-${r.kind}`"
        >
          <span class="os-mono diff-key">{{ r.key }}</span>
          <span class="os-mono diff-val val-old">
            <span v-if="r.kind === 'add'" class="os-faint">—</span>
            <span v-else>{{ renderVal(r.oldVal) }}</span>
          </span>
          <span class="os-mono diff-val val-new">
            <span v-if="r.kind === 'del'" class="os-faint">—</span>
            <span v-else>{{ renderVal(r.newVal) }}</span>
          </span>
        </div>
      </div>
    </div>
  </AppShell>
</template>

<style scoped>
.back-btn {
  padding-left: 6px;
}
.kind-tag {
  font-size: 11px;
  padding: 2px 7px;
  border: 1px solid var(--line);
  border-radius: 6px;
  margin-left: 4px;
}
.show-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
}
.state {
  padding: 40px 22px;
  text-align: center;
  font-size: 13px;
  color: var(--text-muted);
}
.error-state {
  color: var(--err);
}
.content {
  padding: 18px 22px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow: auto;
}
.header-card {
  padding: 14px 16px;
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
}
.header-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.header-meta {
  font-size: 11.5px;
  display: flex;
  gap: 6px;
  align-items: center;
}
.swatch {
  padding: 0 5px;
  border-radius: 4px;
  font-size: 10.5px;
  font-weight: 600;
}
.local-swatch {
  background: var(--ok-soft);
  color: var(--ok);
}
.remote-swatch {
  background: var(--err-soft);
  color: var(--err);
}
.diff-card {
  padding: 0;
}
.diff-head,
.diff-row {
  display: grid;
  grid-template-columns: minmax(180px, 1fr) 2fr 2fr;
  gap: 12px;
  padding: 8px 14px;
  align-items: baseline;
  border-bottom: 1px solid var(--line);
  font-size: 12px;
}
.diff-head {
  background: var(--bg-sunk);
  position: sticky;
  top: 0;
}
.diff-row:last-child {
  border-bottom: none;
}
.diff-row-same {
  color: var(--text-muted);
}
.diff-row-add {
  background: color-mix(in oklch, var(--ok-soft) 60%, transparent);
}
.diff-row-mod {
  background: color-mix(in oklch, var(--warn-soft) 60%, transparent);
}
.diff-row-del {
  background: color-mix(in oklch, var(--err-soft) 55%, transparent);
}
.diff-key {
  font-weight: 500;
  word-break: break-all;
}
.diff-val {
  word-break: break-word;
  white-space: pre-wrap;
}
.val-old {
  color: var(--err);
}
.val-new {
  color: var(--ok);
}
.diff-row-same .val-old,
.diff-row-same .val-new {
  color: var(--text-muted);
}
.diff-empty {
  padding: 24px 16px;
  font-size: 12.5px;
  text-align: center;
}
</style>
