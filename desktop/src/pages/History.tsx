import { Button, Tab, TabList, Text, tokens } from '@fluentui/react-components'
import { useState } from 'react'
import { bytes, get, usePoll } from '../api'
import { Card, Grid, Row, Section, Sparkline, Hint, useAction } from '../ui'

type Point = { ts: number; cpu: number; mem: number; disk: number; rx: number; tx: number; load: number; temp?: number }
const RANGES: Record<string, number> = { '24h': 24, '7d': 168, '30d': 720 }
const when = (ts?: number) => (ts ? new Date(ts * 1000).toLocaleString() : '')
const f1 = (n?: number | null) => (n == null ? '—' : `${n.toFixed(1)}%`)

/** Long-term charts (1-minute averages kept 31 days) and a performance report for the same period. */
export default function History() {
  const [range, setRange] = useState('24h')
  const hours = RANGES[range]
  const hist = usePoll<Point[]>(`/api/metrics/history?hours=${hours}`, 60000)
  // when the report figures were last reset (server time), 0 for never
  const [since, setSince] = useState(() => { try { return +(localStorage.getItem('report-since') ?? 0) } catch { return 0 } })
  const reset = (ts: number) => { setSince(ts); try { localStorage.setItem('report-since', String(ts)) } catch { /* ignore */ } }
  const act = useAction()
  // the server's time at the click: the report on screen can be old (up to a minute, or a saved copy)
  const resetNow = () => act('Reset stats', async () => reset((await get('/api/metrics/report?hours=1')).now))
  const rep = usePoll(`/api/metrics/report?hours=${hours}&since=${since}`, 60000)
  const p = hist.data ?? []
  const r = rep.data
  const span = p.length ? `${when(p[0].ts)} – ${when(p[p.length - 1].ts)}` : 'Collecting — the first point is recorded a minute after Core starts.'
  return (
    <>
      <Section>History & reports</Section>
      <TabList selectedValue={range} onTabSelect={(_, d) => setRange(d.value as string)} size="small" style={{ marginBottom: 8 }}>
        {Object.keys(RANGES).map(k => <Tab key={k} value={k}>{k}</Tab>)}
      </TabList>
      <Hint style={{ marginBottom: 8 }}>{span}</Hint>
      <Grid min={320}>
        <Card><Text weight="semibold">CPU</Text><Sparkline values={p.map(x => x.cpu)} max={100} height={70} label={`CPU, last ${range}`} fmt={n => `${n.toFixed(0)}%`} /></Card>
        <Card><Text weight="semibold">Memory</Text><Sparkline values={p.map(x => x.mem)} max={100} height={70} color={tokens.colorPalettePurpleBorderActive} label={`Memory, last ${range}`} fmt={n => `${n.toFixed(0)}%`} /></Card>
        <Card><Text weight="semibold">Root disk used</Text><Sparkline values={p.map(x => x.disk)} max={100} height={70} color={tokens.colorPaletteMarigoldBorderActive} label={`Root disk used, last ${range}`} fmt={n => `${n.toFixed(1)}%`} /></Card>
        <Card><Text weight="semibold">Network in</Text><Sparkline values={p.map(x => x.rx)} height={70} color={tokens.colorPaletteTealBorderActive} label={`Network in, last ${range}`} fmt={n => `${bytes(n)}/s`} /></Card>
      </Grid>
      {r && (
        <Card style={{ marginTop: 8 }}>
          <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 8, marginBottom: 8 }}>
            <Text weight="semibold" style={{ marginRight: 'auto' }}>Report · last {range}{since > r.now - hours * 3600 ? `, counted since reset at ${when(since)}` : ''}</Text>
            {since > 0 && <Button size="small" appearance="subtle" onClick={() => reset(0)}>Show whole period</Button>}
            <Button size="small" disabled={!r.now} onClick={resetNow}>Reset stats</Button>
          </div>
          <Grid min={260}>
            <div>
              <Row k="CPU average" v={f1(r.cpu.avg)} />
              <Row k="CPU peak" v={r.cpu.peak ? `${f1(r.cpu.peak.value)} at ${when(r.cpu.peak.ts)}` : '—'} />
              <Row k="Memory average" v={f1(r.memory.avg)} />
              <Row k="Memory peak" v={r.memory.peak ? `${f1(r.memory.peak.value)} at ${when(r.memory.peak.ts)}` : '—'} />
              <Row k="Disk" v={r.disk.latest != null ? `${f1(r.disk.start)} → ${f1(r.disk.latest)}` : '—'} />
              <Row k="Hottest CPU" v={r.temperature.peak != null ? `${r.temperature.peak.toFixed(0)} °C` : '—'} />
            </div>
            <div>
              <Row k="Received" v={bytes(r.network.received)} />
              <Row k="Sent" v={bytes(r.network.sent)} />
              <Row k="Deploys" v={`${r.deploys.total} (${r.deploys.failed} failed)`} />
              <Row k="Task failures" v={r.task_failures} />
              {r.uptime.map((u: any) => <Row key={u.name} k={`Uptime · ${u.name}`} v={u.uptime == null ? 'no checks yet' : `${u.uptime.toFixed(2)}% of ${u.checks} checks`} />)}
            </div>
          </Grid>
        </Card>
      )}
    </>
  )
}
