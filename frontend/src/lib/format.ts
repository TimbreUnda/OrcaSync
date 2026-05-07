const rtf =
  typeof Intl !== 'undefined' && 'RelativeTimeFormat' in Intl
    ? new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' })
    : null

export function formatRelative(iso: string | null): string {
  if (!iso) return '—'
  const t = Date.parse(iso)
  if (Number.isNaN(t)) return '—'
  const diff = Date.now() - t
  if (!rtf) return new Date(t).toLocaleString()
  const abs = Math.abs(diff)
  const sec = Math.round(diff / 1000)
  if (abs < 60_000) return rtf.format(-sec, 'second')
  if (abs < 3_600_000) return rtf.format(-Math.round(sec / 60), 'minute')
  if (abs < 86_400_000) return rtf.format(-Math.round(sec / 3600), 'hour')
  return rtf.format(-Math.round(sec / 86_400), 'day')
}

export function formatStamp(iso: string | null): string {
  if (!iso) return '—'
  const t = Date.parse(iso)
  if (Number.isNaN(t)) return '—'
  return new Date(t).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}
