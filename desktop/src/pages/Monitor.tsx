import {
  Button, Input, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Search20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { bytes, duration, pct, usePoll } from '../api'
import { Card, ErrorBar, Grid, Hint, Meter, Page, Row, Section, Sparkline } from '../ui'
import type { Sample } from './Dashboard'
import History from './History'

type Proc = { pid: number; name: string; cpu: number; mem: number; user: string | null }
type Sensor = { label: string; temp: number; max: number | null; critical: number | null }
type Details = {
  sensors: Sensor[]
  interfaces: { name: string; rx: number; tx: number; rx_total: number; tx_total: number }[]
  disks: { name: string; mount: string; fs: string; total: number; available: number; read: number; write: number }[]
  freq: number[]
  processes: number
  mem_available: number
  mem_free: number
  boot: number
}

const ghz = (mhz?: number) => (mhz ? `${(mhz / 1000).toFixed(2)} GHz` : '—')

/** A live chart with its current value in the title. */
function Chart({ title, values, max, color, fmt }: { title: string; values: number[]; max?: number; color?: string; fmt?: (n: number) => string }) {
  return (
    <Card>
      <Text weight="semibold">{title}</Text>
      <Sparkline values={values} max={max} height={90} color={color} label={`${title.split(' · ')[0]}, last 10 minutes`} fmt={fmt} />
    </Card>
  )
}

export default function Monitor() {
  const hist = usePoll<Sample[]>('/api/system/history', 2000)
  const det = usePoll<Details>('/api/system/details', 2000)
  const procs = usePoll<Proc[]>('/api/system/processes', 3000)
  const i = usePoll('/api/system/info', 0).data
  const [q, setQ] = useState('')
  // the busiest few first; the rest on request, so the page does not turn into a 100-row list
  const [all, setAll] = useState(false)
  const h = hist.data ?? []
  const m = h[h.length - 1]
  const d = det.data
  const list = (procs.data ?? []).filter(p => p.name.toLowerCase().includes(q.toLowerCase()) || String(p.pid) === q)
  const freq = d?.freq?.filter(Boolean) ?? []
  const hasTemp = h.some(x => x.cpu_temp != null)

  return (
    <Page title="Monitor">
      <ErrorBar error={hist.error ?? det.error ?? procs.error} onRetry={hist.refresh} />
      <Grid min={320}>
        <Chart title={`CPU · ${m?.cpu.toFixed(0) ?? 0}%`} values={h.map(x => x.cpu)} max={100} fmt={n => `${n.toFixed(0)}%`} />
        <Chart title={`Memory · ${bytes(m?.mem_used)} / ${bytes(m?.mem_total)}`} values={h.map(x => pct(x.mem_used, x.mem_total))} max={100} color={tokens.colorPalettePurpleBorderActive} fmt={n => `${n.toFixed(0)}%`} />
        <Chart title={`Network · ↓ ${bytes(m?.net_rx)}/s ↑ ${bytes(m?.net_tx)}/s`} values={h.map(x => x.net_rx + x.net_tx)} color={tokens.colorPaletteTealBorderActive} fmt={n => `${bytes(n)}/s`} />
        <Chart title={`Disk · read ${bytes(m?.disk_read)}/s · write ${bytes(m?.disk_write)}/s`} values={h.map(x => x.disk_read + x.disk_write)} color={tokens.colorPaletteMarigoldBorderActive} fmt={n => `${bytes(n)}/s`} />
        {hasTemp && <Chart title={`CPU temperature · ${m?.cpu_temp?.toFixed(0) ?? '—'} °C`} values={h.map(x => x.cpu_temp ?? 0)} max={100} color={(m?.cpu_temp ?? 0) > 85 ? tokens.colorPaletteRedBorderActive : tokens.colorPaletteDarkOrangeBorderActive} fmt={n => `${n.toFixed(0)} °C`} />}
        {m?.gpus.map((g, i) => (
          <Chart key={i} title={`${g.model} · ${g.usage?.toFixed(0) ?? '—'}%`} values={h.map(x => x.gpus[i]?.usage ?? 0)} max={100} color={tokens.colorPaletteGreenBorderActive} fmt={n => `${n.toFixed(0)}%`} />
        ))}
      </Grid>

      <Grid min={320}>
        <div>
          <Section>System</Section>
          <Card>
            <Row k="Uptime" v={duration(m?.uptime)} />
            <Row k="Started" v={d?.boot ? new Date(d.boot * 1000).toLocaleString() : undefined} />
            <Row k="Load average (1 · 5 · 15 min)" v={m?.load.map(l => l.toFixed(2)).join(' · ')} />
            <Row k="Processes" v={d?.processes} />
            <Row k="Logical processors" v={m?.cores.length} />
            <Row k="CPU speed (average)" v={freq.length ? ghz(freq.reduce((a, b) => a + b, 0) / freq.length) : undefined} />
          </Card>
        </div>
        <div>
          <Section>Memory</Section>
          <Card>
            <Row k="In use" v={`${bytes(m?.mem_used)} of ${bytes(m?.mem_total)} (${pct(m?.mem_used, m?.mem_total).toFixed(0)}%)`} />
            <Row k="Available to programs" v={bytes(d?.mem_available)} />
            <Row k="Cache and buffers" v={d ? bytes(Math.max(0, d.mem_available - d.mem_free)) : undefined} />
            <Row k="Completely free" v={bytes(d?.mem_free)} />
            <Row k="Swap" v={`${bytes(m?.swap_used)} of ${bytes(m?.swap_total)}`} />
          </Card>
          <Hint style={{ marginTop: 4 }}>Linux uses spare memory as cache and gives it back when programs need it.</Hint>
        </div>
      </Grid>

      <Section>Processes{d?.processes ? ` · ${d.processes} running, busiest first` : ''}</Section>
      <Card style={{ padding: 0 }}>
        <div style={{ padding: '12px 16px' }}>
          <Input aria-label="Filter processes" contentBefore={<Search20Regular />} placeholder="Filter by name or PID" value={q} onChange={(_, d) => setQ(d.value)} />
        </div>
        <Table size="small" aria-label="Processes">
          <TableHeader>
            <TableRow>
              <TableHeaderCell>Name</TableHeaderCell>
              <TableHeaderCell style={{ width: 100 }}>PID</TableHeaderCell>
              <TableHeaderCell style={{ width: 120 }}>CPU</TableHeaderCell>
              <TableHeaderCell style={{ width: 120 }}>Memory</TableHeaderCell>
              <TableHeaderCell style={{ width: 100 }}>User ID</TableHeaderCell>
            </TableRow>
          </TableHeader>
          <TableBody>
            {list.slice(0, all || q ? 100 : 15).map(p => (
              <TableRow key={p.pid}>
                <TableCell>{p.name}</TableCell>
                <TableCell>{p.pid}</TableCell>
                <TableCell>{p.cpu.toFixed(1)}%</TableCell>
                <TableCell>{bytes(p.mem)}</TableCell>
                <TableCell>{p.user ?? '—'}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {!q && !all && list.length > 15 && <Button appearance="subtle" style={{ margin: '4px 8px 8px' }} onClick={() => setAll(true)}>Show all {list.length}</Button>}
      </Card>

      <Section>Temperatures</Section>
      {d?.sensors?.length ? (
        <Grid min={220}>
          {d.sensors.map((s, i) => {
            const limit = s.critical ?? 100
            return (
              <Card key={`${s.label}-${i}`}>
                <Text size={200} block style={{ color: tokens.colorNeutralForeground2 }}>{s.label}</Text>
                <Text size={500} weight="semibold" block style={{ margin: '2px 0 6px' }}>{s.temp.toFixed(0)} °C</Text>
                <Meter value={(s.temp / limit) * 100} label={`${s.label}, share of its limit`} />
                <Hint style={{ marginTop: 6 }}>{[s.max != null && `highest ${s.max.toFixed(0)} °C`, s.critical != null && `limit ${s.critical.toFixed(0)} °C`].filter(Boolean).join(' · ') || ' '}</Hint>
              </Card>
            )
          })}
        </Grid>
      ) : <Card><Text>No temperature sensors found. On Ubuntu, install <code>lm-sensors</code> and run <code>sudo sensors-detect</code> to find more.</Text></Card>}

      <Section>Logical processors</Section>
      <Card>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(140px, 1fr))', gap: 12 }}>
          {m?.cores.map((c, i) => (
            <div key={i}>
              <Text size={200} style={{ color: tokens.colorNeutralForeground2 }}>CPU {i} · {c.toFixed(0)}%{d?.freq?.[i] ? ` · ${ghz(d.freq[i])}` : ''}</Text>
              <Meter value={c} label={`CPU ${i}`} />
            </div>
          ))}
        </div>
      </Card>

      <Section>Drives</Section>
      <Card style={{ padding: 0 }}>
        <Table size="small" aria-label="Drives">
          <TableHeader>
            <TableRow>
              <TableHeaderCell>Mounted at</TableHeaderCell>
              <TableHeaderCell>Device</TableHeaderCell>
              <TableHeaderCell style={{ width: 220 }}>Used</TableHeaderCell>
              <TableHeaderCell style={{ width: 110 }}>Read</TableHeaderCell>
              <TableHeaderCell style={{ width: 110 }}>Write</TableHeaderCell>
            </TableRow>
          </TableHeader>
          <TableBody>
            {(d?.disks ?? []).map(x => {
              const used = pct(x.total - x.available, x.total)
              return (
                <TableRow key={x.mount}>
                  <TableCell>{x.mount}</TableCell>
                  <TableCell>{x.name} · {x.fs}</TableCell>
                  <TableCell>
                    <Text size={200} block>{used.toFixed(0)}% · {bytes(x.available)} free of {bytes(x.total)}</Text>
                    <Meter value={used} label={`${x.mount} used`} />
                  </TableCell>
                  <TableCell>{bytes(x.read)}/s</TableCell>
                  <TableCell>{bytes(x.write)}/s</TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </Card>

      <Section>Network interfaces</Section>
      <Card style={{ padding: 0 }}>
        <Table size="small" aria-label="Network interfaces">
          <TableHeader>
            <TableRow>
              <TableHeaderCell>Interface</TableHeaderCell>
              <TableHeaderCell>Download</TableHeaderCell>
              <TableHeaderCell>Upload</TableHeaderCell>
              <TableHeaderCell>Received since start</TableHeaderCell>
              <TableHeaderCell>Sent since start</TableHeaderCell>
            </TableRow>
          </TableHeader>
          <TableBody>
            {(d?.interfaces ?? []).map(n => (
              <TableRow key={n.name}>
                <TableCell>{n.name}</TableCell>
                <TableCell>{bytes(n.rx)}/s</TableCell>
                <TableCell>{bytes(n.tx)}/s</TableCell>
                <TableCell>{bytes(n.rx_total)}</TableCell>
                <TableCell>{bytes(n.tx_total)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>

      <Section>Hardware</Section>
      <Card>
        <Row k="Processor" v={i?.cpu} />
        <Row k="Cores" v={i && `${i.cores_physical} physical · ${i.cores_logical} logical`} />
        <Row k="Memory" v={bytes(i?.mem_total)} />
        <Row k="Graphics" v={i?.gpus?.map((g: any) => g.model).join(', ') || 'None detected'} />
        <Row k="Virtualization" v={i ? `${i.virtualization.cpu_support ? 'CPU supported' : 'CPU unsupported'} · ${i.virtualization.kvm ? 'KVM ready' : 'KVM not available'}` : undefined} />
        <Row k="System" v={i && `${i.os} · kernel ${i.kernel} · ${i.arch}`} />
        <Row k="Techomato Core" v={i?.core_version} />
      </Card>

      <History />
    </Page>
  )
}
