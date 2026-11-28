import { Text, tokens } from '@fluentui/react-components'
import {
  BoxMultiple24Regular, DeveloperBoard24Regular, Server24Regular, Temperature24Regular,
} from '@fluentui/react-icons'
import { bytes, duration, pct, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Meter, Page, Section, Sparkline, StatusDot } from '../ui'
import Activity from './Activity'

export type Sample = {
  ts: number; cpu: number; cores: number[]; mem_used: number; mem_total: number; swap_used: number; swap_total: number
  net_rx: number; net_tx: number; disk_read: number; disk_write: number; cpu_temp: number | null; uptime: number; load: number[]
  gpus: { model: string; usage: number | null; mem_used: number | null; mem_total: number | null; temp: number | null }[]
}

function Tile({ label, value, sub, series, max, meter, color }: { label: string; value: string; sub?: string; series?: number[]; max?: number; meter?: number; color?: string }) {
  return (
    <Card>
      <Text size={200} block style={{ color: tokens.colorNeutralForeground2 }}>{label}</Text>
      <Text size={600} weight="semibold" block style={{ margin: '4px 0 2px' }}>{value}</Text>
      <Text size={200} block style={{ color: tokens.colorNeutralForeground3, minHeight: 16 }}>{sub}</Text>
      {meter != null && <div style={{ marginTop: 10 }}><Meter value={meter} /></div>}
      {series && <div style={{ marginTop: 10 }}><Sparkline values={series} max={max} color={color} /></div>}
    </Card>
  )
}

function Row({ k, v }: { k: string; v?: string | number | null }) {
  return (
    <div style={{ display: 'flex', justifyContent: 'space-between', gap: 16, padding: '6px 0', borderBottom: `1px solid ${tokens.colorNeutralStroke3}` }}>
      <Text style={{ color: tokens.colorNeutralForeground2 }}>{k}</Text>
      <Text className="selectable" style={{ textAlign: 'right' }}>{v ?? '—'}</Text>
    </div>
  )
}

export default function Dashboard() {
  const hist = usePoll<Sample[]>('/api/system/history', 2000)
  const info = usePoll('/api/system/info', 0)
  const ctr = usePoll('/api/containers', 10000)
  const vms = usePoll<any[]>('/api/vms', 10000)
  const h = hist.data ?? []
  const m = h[h.length - 1]
  const i = info.data

  if (!m && hist.loading) return <Page title="Home"><Loading /></Page>
  const memPct = pct(m?.mem_used, m?.mem_total)
  const rootDisk = i?.disks?.find((d: any) => d.mount === '/') ?? i?.disks?.[0]
  const diskPct = rootDisk ? pct(rootDisk.total - rootDisk.available, rootDisk.total) : 0
  const running = ctr.data?.containers?.filter((c: any) => c.State === 'running').length
  const vmRunning = vms.data?.filter(v => v.state === 'running').length
  const health = [
    m && m.cpu > 90 && 'CPU is above 90%',
    memPct > 90 && 'Memory is above 90%',
    diskPct > 90 && `Disk ${rootDisk?.mount} is above 90% full`,
    m?.cpu_temp && m.cpu_temp > 85 && `CPU temperature is ${m.cpu_temp.toFixed(0)}°C`,
  ].filter(Boolean) as string[]

  return (
    <Page title="Home">
      <ErrorBar error={hist.error} onRetry={hist.refresh} />
      <Card style={{ display: 'flex', alignItems: 'center', gap: 20, marginBottom: 8 }}>
        <Server24Regular style={{ fontSize: 40, width: 40, height: 40, color: 'var(--accent)' }} />
        <div style={{ flexGrow: 1 }}>
          <Text size={500} weight="semibold" block>{i?.hostname ?? 'This server'}</Text>
          <Text style={{ color: tokens.colorNeutralForeground2 }}>{i?.os} · kernel {i?.kernel} · up {duration(m?.uptime)}</Text>
        </div>
        <div style={{ display: 'flex', alignItems: 'center' }}>
          <StatusDot ok={!health.length} warn={!!health.length} />
          <Text weight="semibold">{health.length ? health.join(' · ') : 'Healthy'}</Text>
        </div>
      </Card>

      <Grid min={220}>
        <Tile label="CPU" value={`${m?.cpu.toFixed(0) ?? 0}%`} sub={`Load ${m?.load.map(l => l.toFixed(2)).join(' ') ?? '—'}`} series={h.map(x => x.cpu)} max={100} />
        <Tile label="Memory" value={`${memPct.toFixed(0)}%`} sub={`${bytes(m?.mem_used)} of ${bytes(m?.mem_total)}`} series={h.map(x => pct(x.mem_used, x.mem_total))} max={100} color={tokens.colorPalettePurpleBorderActive} />
        <Tile label="Network" value={`↓ ${bytes(m?.net_rx)}/s`} sub={`↑ ${bytes(m?.net_tx)}/s`} series={h.map(x => x.net_rx + x.net_tx)} color={tokens.colorPaletteTealBorderActive} />
        <Tile label="Disk I/O" value={`${bytes((m?.disk_read ?? 0) + (m?.disk_write ?? 0))}/s`} sub={`Read ${bytes(m?.disk_read)}/s · Write ${bytes(m?.disk_write)}/s`} series={h.map(x => x.disk_read + x.disk_write)} color={tokens.colorPaletteMarigoldBorderActive} />
        <Tile label={`Storage ${rootDisk?.mount ?? ''}`} value={`${diskPct.toFixed(0)}%`} sub={rootDisk ? `${bytes(rootDisk.available)} free of ${bytes(rootDisk.total)}` : undefined} meter={diskPct} />
        <Tile label="Swap" value={bytes(m?.swap_used)} sub={`of ${bytes(m?.swap_total)}`} meter={pct(m?.swap_used, m?.swap_total)} />
      </Grid>

      <Section>Workloads</Section>
      <Grid min={220}>
        <Card style={{ display: 'flex', gap: 14, alignItems: 'center' }}>
          <BoxMultiple24Regular />
          <div><Text weight="semibold" block>Containers</Text><Text size={200}>{ctr.error ? 'Engine unavailable' : `${running ?? '—'} running of ${ctr.data?.containers?.length ?? '—'}`}</Text></div>
        </Card>
        <Card style={{ display: 'flex', gap: 14, alignItems: 'center' }}>
          <Server24Regular />
          <div><Text weight="semibold" block>Virtual machines</Text><Text size={200}>{vms.error ? 'libvirt unavailable' : `${vmRunning ?? '—'} running of ${vms.data?.length ?? '—'}`}</Text></div>
        </Card>
        <Card style={{ display: 'flex', gap: 14, alignItems: 'center' }}>
          <Temperature24Regular />
          <div><Text weight="semibold" block>CPU temperature</Text><Text size={200}>{m?.cpu_temp != null ? `${m.cpu_temp.toFixed(0)} °C` : 'No sensor'}</Text></div>
        </Card>
        {m?.gpus.map((g, n) => (
          <Card key={n} style={{ display: 'flex', gap: 14, alignItems: 'center' }}>
            <DeveloperBoard24Regular />
            <div style={{ flexGrow: 1 }}>
              <Text weight="semibold" block>{g.model}</Text>
              <Text size={200}>{g.usage != null ? `${g.usage.toFixed(0)}% · ` : ''}{bytes(g.mem_used)} / {bytes(g.mem_total)}{g.temp != null ? ` · ${g.temp.toFixed(0)} °C` : ''}</Text>
            </div>
          </Card>
        ))}
      </Grid>

      <Activity />

      <Section>Hardware</Section>
      <Card>
        <Row k="Processor" v={i?.cpu} />
        <Row k="Cores" v={i && `${i.cores_physical} physical · ${i.cores_logical} logical`} />
        <Row k="Memory" v={bytes(i?.mem_total)} />
        <Row k="Graphics" v={i?.gpus?.map((g: any) => g.model).join(', ') || 'None detected'} />
        <Row k="Virtualization" v={i ? `${i.virtualization.cpu_support ? 'CPU supported' : 'CPU unsupported'} · ${i.virtualization.kvm ? 'KVM ready' : 'KVM not available'}` : undefined} />
        <Row k="Architecture" v={i?.arch} />
        <Row k="Techomato Core" v={i?.core_version} />
      </Card>
    </Page>
  )
}
