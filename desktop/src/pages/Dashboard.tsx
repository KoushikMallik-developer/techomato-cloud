import { Button, Text, tokens } from '@fluentui/react-components'
import {
  ArrowRight20Regular, BoxMultiple24Regular, ErrorCircle20Filled, Warning20Filled, CloudArrowUp24Regular, Rocket24Regular, Server24Regular,
} from '@fluentui/react-icons'
import type { ReactNode } from 'react'
import { bytes, duration, pct, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Meter, Page, Section, StatusDot, ago, clickable } from '../ui'
import Activity from './Activity'
import { attention } from '../attention.ts'

export type Sample = {
  ts: number; cpu: number; cores: number[]; mem_used: number; mem_total: number; swap_used: number; swap_total: number
  net_rx: number; net_tx: number; disk_read: number; disk_write: number; cpu_temp: number | null; uptime: number; load: number[]
  gpus: { model: string; usage: number | null; mem_used: number | null; mem_total: number | null; temp: number | null }[]
}

const open = (page: string) => { location.hash = page }

/** One number with a bar under it; the details live on Monitor. */
function Glance({ label, value, meter, sub }: { label: string; value: string; meter?: number; sub?: string }) {
  return (
    <div style={{ minWidth: 0 }}>
      <Text size={200} block style={{ color: tokens.colorNeutralForeground2 }}>{label}</Text>
      <Text size={500} weight="semibold" block style={{ margin: '2px 0 6px' }}>{value}</Text>
      {meter != null && <Meter value={meter} label={label} />}
      {sub && <Text size={200} block style={{ color: tokens.colorNeutralForeground3, marginTop: 4 }}>{sub}</Text>}
    </div>
  )
}

/** A part of the server, opening its page on click. */
function Part({ icon, title, page, children }: { icon: ReactNode; title: string; page: string; children: ReactNode }) {
  return (
    <Card style={{ padding: 0 }}>
      <span {...clickable(() => open(page))} style={{ display: 'flex', gap: 14, alignItems: 'center', padding: '16px 20px', borderRadius: 8, cursor: 'default' }}>
        {icon}
        <div style={{ flexGrow: 1, minWidth: 0 }}><Text weight="semibold" block>{title}</Text><Text size={200}>{children}</Text></div>
        <ArrowRight20Regular style={{ color: tokens.colorNeutralForeground3 }} />
      </span>
    </Card>
  )
}

export default function Dashboard() {
  const now = usePoll<Sample>('/api/system/metrics', 5000)
  const info = usePoll('/api/system/info', 0)
  const apps = usePoll<Record<string, { running: number; total: number }>>('/api/apps/status', 15000)
  const ctr = usePoll('/api/containers', 15000)
  const vms = usePoll<any[]>('/api/vms', 15000)
  const backups = usePoll('/api/backups', 30000)
  const appList = usePoll<any[]>('/api/apps', 30000)
  const outside = usePoll('/api/reachability', 60000)
  const conn = usePoll('/api/connectivity', 300000)
  const alerts = usePoll<any[]>('/api/alerts', 30000)
  const security = usePoll('/api/security', 300000)
  const m = now.data
  const i = info.data

  if (!m && now.loading) return <Page title="Home"><Loading /></Page>
  const memPct = pct(m?.mem_used, m?.mem_total)
  const rootDisk = i?.disks?.find((d: any) => d.mount === '/') ?? i?.disks?.[0]
  const diskPct = rootDisk ? pct(rootDisk.total - rootDisk.available, rootDisk.total) : 0
  const health = [
    m && m.cpu > 90 && 'CPU is above 90%',
    memPct > 90 && 'Memory is above 90%',
    diskPct > 90 && `Disk ${rootDisk?.mount} is above 90% full`,
    m?.cpu_temp && m.cpu_temp > 85 && `CPU temperature is ${m.cpu_temp.toFixed(0)}°C`,
  ].filter(Boolean) as string[]
  const appStates = Object.values(apps.data ?? {})
  const allTodo = attention(appList.data, outside.data, conn.data?.domains, backups.data?.config, Date.now() / 1000, alerts.data ?? [], security.data?.updates?.security ?? 0)
  const todo = allTodo.slice(0, 4)
  const running = ctr.data?.containers?.filter((c: any) => c.State === 'running').length
  const vmRunning = vms.data?.filter(v => v.state === 'running').length
  const b = backups.data?.config

  return (
    <Page title="Home">
      <ErrorBar error={now.error} onRetry={now.refresh} />
      <Card style={{ display: 'flex', alignItems: 'center', gap: 20, marginBottom: 8 }}>
        <Server24Regular style={{ fontSize: 40, width: 40, height: 40, color: 'var(--accent)' }} />
        <div style={{ flexGrow: 1 }}>
          <Text size={500} weight="semibold" block>{i?.hostname ?? 'This server'}</Text>
          <Text style={{ color: tokens.colorNeutralForeground2 }}>{i?.os} · kernel {i?.kernel} · up {duration(m?.uptime)}</Text>
        </div>
        <div style={{ display: 'flex', alignItems: 'center' }}>
          <StatusDot ok={!now.stale && !health.length} warn={!now.stale && !!health.length} />
          <Text weight="semibold">{now.stale ? 'Status unknown: Core not reachable' : health.length ? health.join(' · ') : 'Healthy'}</Text>
        </div>
      </Card>

      <Section>Needs attention</Section>
      <Card style={{ marginBottom: 8 }}>
        {todo.length ? todo.map((t, n) => (
          <div key={n} style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '6px 0', borderTop: n ? `1px solid ${tokens.colorNeutralStroke3}` : undefined }}>
            {t.bad ? <ErrorCircle20Filled aria-label="Problem" color={tokens.colorPaletteRedForeground1} /> : <Warning20Filled aria-label="Check" color={tokens.colorStatusWarningForeground1} />}
            <Text style={{ flexGrow: 1 }}>{t.text}</Text>
            <Button size="small" onClick={() => open(t.page)}>{t.action}</Button>
          </div>
        )).concat(allTodo.length > 4 ? [<Text key="more" size={200} block style={{ color: tokens.colorNeutralForeground3, paddingTop: 6 }}>and {allTodo.length - 4} more: fix these first, then the rest show here</Text>] : []) : (
          <div style={{ display: 'flex', alignItems: 'center' }}>
            <StatusDot ok />
            <Text>Nothing needs attention: deploys succeeded, the internet reaches your ports, DNS points here and backups are recent.</Text>
          </div>
        )}
      </Card>

      <Card>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(160px, 1fr))', gap: 24, alignItems: 'start' }}>
          <Glance label="CPU" value={`${m?.cpu.toFixed(0) ?? 0}%`} meter={m?.cpu} sub={`Load ${m?.load[0]?.toFixed(2) ?? '—'}`} />
          <Glance label="Memory" value={`${memPct.toFixed(0)}%`} meter={memPct} sub={`${bytes(m?.mem_used)} of ${bytes(m?.mem_total)}`} />
          <Glance label={rootDisk?.mount === '/' || !rootDisk ? 'System disk' : `Disk ${rootDisk.mount}`} value={`${diskPct.toFixed(0)}%`} meter={diskPct} sub={rootDisk ? `${bytes(rootDisk.available)} free` : undefined} />
          <Glance label="CPU temperature" value={m?.cpu_temp != null ? `${m.cpu_temp.toFixed(0)} °C` : '—'} meter={m?.cpu_temp ?? undefined} sub={m?.cpu_temp != null ? undefined : 'No sensor'} />
        </div>
        <div style={{ marginTop: 12 }}>
          <Button appearance="subtle" icon={<ArrowRight20Regular />} iconPosition="after" onClick={() => open('monitor')}>Charts, every sensor and processes in Monitor</Button>
        </div>
      </Card>

      <Section>What is running</Section>
      <Grid min={240}>
        <Part icon={<Rocket24Regular />} title="Apps" page="apps">
          {apps.error ? 'Not available' : `${appStates.filter(a => a.running > 0).length} running of ${appStates.length}`}
        </Part>
        <Part icon={<BoxMultiple24Regular />} title="Containers" page="containers">
          {ctr.error ? 'Engine unavailable' : `${running ?? '—'} running of ${ctr.data?.containers?.length ?? '—'}`}
        </Part>
        <Part icon={<Server24Regular />} title="Virtual machines" page="vms">
          {vms.error ? 'libvirt unavailable' : `${vmRunning ?? '—'} running of ${vms.data?.length ?? '—'}`}
        </Part>
        <Part icon={<CloudArrowUp24Regular />} title="Backups" page="backups">
          {!b?.repo ? 'Not set up' : b.running ? 'Backing up now' : !b.last_run ? 'Not run yet' : `Last ${ago(b.last_run)}${b.last_result?.startsWith('Failed') ? ' · failed' : ''}`}
        </Part>
      </Grid>

      <Activity />
    </Page>
  )
}
