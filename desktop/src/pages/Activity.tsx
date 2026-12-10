import { Badge, Text, tokens } from '@fluentui/react-components'
import { usePoll } from '../api'
import { Card, Section, ago, exact } from '../ui'

type Item = { ts: number; kind: 'change' | 'alert' | 'deploy'; text: string; bad?: boolean; old?: boolean }

// "POST /api/apps/web/deploy" → "apps · web · deploy"
const describe = (method: string, path: string) => {
  const parts = path.replace(/^\/api\//, '').split('/').filter(Boolean)
  const verb = method === 'DELETE' ? 'delete' : parts.length > 2 ? '' : method === 'POST' ? 'save' : method.toLowerCase()
  return [...parts, verb].filter(Boolean).join(' · ')
}

/** One timeline of recent changes (audit log), alerts and deploys. */
export default function Activity() {
  const audit = usePoll<any[]>('/api/audit', 15000)
  const alerts = usePoll<any[]>('/api/alerts', 15000)
  const apps = usePoll<any[]>('/api/apps', 15000)
  const items: Item[] = [
    ...(audit.error ? [] : audit.data ?? []).filter(a => !a.path.startsWith('/api/mfa')).map(a => ({ ts: a.ts, kind: 'change' as const, text: `${a.user}: ${describe(a.method, a.path)}${a.status >= 400 ? ' · failed' : ''}`, bad: a.status >= 400 })),
    ...(alerts.data ?? []).map(a => ({ ts: a.ts, kind: 'alert' as const, text: `${a.title} — ${a.message}`, bad: a.level === 'error' })),
    ...(apps.data ?? []).flatMap(a => a.deploys.map((d: any) => ({ ts: d.ts, kind: 'deploy' as const, text: `${a.name}: deploy ${d.status} (${d.reason})`, bad: d.status === 'failed', old: d.status === 'superseded' }))),
  ].sort((a, b) => b.ts - a.ts).slice(0, 15)
  // red only for failures; deploys are green, replaced ones grey
  const color = { change: 'informative', alert: 'warning', deploy: 'success' } as const
  return (
    <>
      <Section>Recent activity</Section>
      <Card>
        {!items.length && <Text style={{ color: tokens.colorNeutralForeground3 }}>Nothing yet. Changes, deploys and alerts show up here.</Text>}
        {items.map((it, i) => (
          <div key={i} style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '6px 0', borderTop: i ? `1px solid ${tokens.colorNeutralStroke3}` : undefined }}>
            <Badge appearance="tint" color={it.bad ? 'danger' : it.old ? 'subtle' : color[it.kind]} style={{ width: 64 }}>{it.kind}</Badge>
            <Text style={{ flexGrow: 1 }} truncate wrap={false}>{it.text}</Text>
            <Text size={200} title={exact(it.ts)} style={{ color: tokens.colorNeutralForeground3, flexShrink: 0 }}>{ago(it.ts)}</Text>
          </div>
        ))}
      </Card>
    </>
  )
}
