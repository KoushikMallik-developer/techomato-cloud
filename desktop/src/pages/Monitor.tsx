import {
  Input, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Search20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { bytes, pct, usePoll } from '../api'
import { Card, ErrorBar, Grid, Meter, Page, Section, Sparkline } from '../ui'
import type { Sample } from './Dashboard'
import History from './History'

type Proc = { pid: number; name: string; cpu: number; mem: number; user: string | null }

export default function Monitor() {
  const hist = usePoll<Sample[]>('/api/system/history', 2000)
  const procs = usePoll<Proc[]>('/api/system/processes', 3000)
  const [q, setQ] = useState('')
  const h = hist.data ?? []
  const m = h[h.length - 1]
  const list = (procs.data ?? []).filter(p => p.name.toLowerCase().includes(q.toLowerCase()) || String(p.pid) === q)

  return (
    <Page title="Monitor">
      <ErrorBar error={hist.error ?? procs.error} onRetry={hist.refresh} />
      <Grid min={320}>
        <Card>
          <Text weight="semibold">CPU · {m?.cpu.toFixed(0) ?? 0}%</Text>
          <Sparkline values={h.map(x => x.cpu)} max={100} height={90} />
        </Card>
        <Card>
          <Text weight="semibold">Memory · {bytes(m?.mem_used)} / {bytes(m?.mem_total)}</Text>
          <Sparkline values={h.map(x => pct(x.mem_used, x.mem_total))} max={100} height={90} color={tokens.colorPalettePurpleBorderActive} />
        </Card>
        <Card>
          <Text weight="semibold">Network · ↓ {bytes(m?.net_rx)}/s ↑ {bytes(m?.net_tx)}/s</Text>
          <Sparkline values={h.map(x => x.net_rx + x.net_tx)} height={90} color={tokens.colorPaletteTealBorderActive} />
        </Card>
        {m?.gpus.map((g, i) => (
          <Card key={i}>
            <Text weight="semibold">{g.model} · {g.usage?.toFixed(0) ?? '—'}%</Text>
            <Sparkline values={h.map(x => x.gpus[i]?.usage ?? 0)} max={100} height={90} color={tokens.colorPaletteGreenBorderActive} />
          </Card>
        ))}
      </Grid>

      <Section>Logical processors</Section>
      <Card>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(120px, 1fr))', gap: 12 }}>
          {m?.cores.map((c, i) => (
            <div key={i}>
              <Text size={200} style={{ color: tokens.colorNeutralForeground2 }}>CPU {i} · {c.toFixed(0)}%</Text>
              <Meter value={c} />
            </div>
          ))}
        </div>
      </Card>

      <History />
      <Section>Processes</Section>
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
            {list.map(p => (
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
      </Card>
    </Page>
  )
}
