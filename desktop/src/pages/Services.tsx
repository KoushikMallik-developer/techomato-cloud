import {
  Badge, Button, Input, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Table, TableBody, TableCell, TableHeader,
  TableHeaderCell, TableRow, Text, ToggleButton, tokens,
} from '@fluentui/react-components'
import { ArrowClockwise20Regular, MoreHorizontal20Regular, Play20Regular, Search20Regular, RecordStop20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { post, usePoll } from '../api'
import { Card, ErrorBar, Loading, Page, StatusDot, useAction, locked, confirmAsk } from '../ui'

type Unit = { unit: string; load: string; active: string; sub: string; description: string }

export default function Services() {
  const { data, error, loading, refresh } = usePoll<{ units: Unit[]; files: { unit_file: string; state: string }[] }>('/api/services', 5000)
  const act = useAction()
  const [q, setQ] = useState('')
  const [runningOnly, setRunningOnly] = useState(false)
  const enabled = new Map((data?.files ?? []).map(f => [f.unit_file, f.state]))
  const list = (data?.units ?? [])
    .filter(u => !runningOnly || u.sub === 'running')
    .filter(u => `${u.unit} ${u.description}`.toLowerCase().includes(q.toLowerCase()))
  const run = async (u: Unit, a: string) => { await act(`${a} ${u.unit}`, () => post(`/api/services/${encodeURIComponent(u.unit)}/${a}`)); refresh() }

  return (
    <Page title="Services">
      <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
        <Input aria-label="Find a service" contentBefore={<Search20Regular />} placeholder="Find a service" value={q} onChange={(_, d) => setQ(d.value)} style={{ width: 320 }} />
        <ToggleButton checked={runningOnly} onClick={() => setRunningOnly(!runningOnly)}>Running only</ToggleButton>
        <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      </div>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : (
        <Card style={{ padding: 0 }}>
          <Table size="small" aria-label="Services">
            <TableHeader><TableRow>
              <TableHeaderCell>Service</TableHeaderCell><TableHeaderCell>Description</TableHeaderCell>
              <TableHeaderCell style={{ width: 140 }}>Status</TableHeaderCell><TableHeaderCell style={{ width: 110 }}>Startup</TableHeaderCell>
              <TableHeaderCell style={{ width: 100 }} />
            </TableRow></TableHeader>
            <TableBody>
              {list.map(u => {
                const up = u.active === 'active'
                const start = enabled.get(u.unit)
                return (
                  <TableRow key={u.unit}>
                    <TableCell><StatusDot ok={up} warn={u.active === 'failed'} /><Text weight="semibold">{u.unit.replace(/\.service$/, '')}</Text></TableCell>
                    <TableCell><Text size={200}>{u.description}</Text></TableCell>
                    <TableCell>{u.active === 'failed' ? <Badge color="danger">Failed</Badge> : `${u.active} (${u.sub})`}</TableCell>
                    <TableCell>{start ?? '—'}</TableCell>
                    <TableCell>
                      {up
                        ? <Button disabled={locked()} appearance="subtle" icon={<RecordStop20Regular />} aria-label={`Stop ${u.unit}`} title="Stop" onClick={async () => await confirmAsk(`Stop ${u.unit}?`, 'It stays stopped until you start it again or the server restarts. Stopping docker, ssh or techomato-core cuts off everything that uses them.', 'Stop') && run(u, 'stop')} />
                        : <Button disabled={locked()} appearance="subtle" icon={<Play20Regular />} aria-label={`Start ${u.unit}`} title="Start" onClick={() => run(u, 'start')} />}
                      <Menu>
                        <MenuTrigger><Button appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`More actions for ${u.unit}`} /></MenuTrigger>
                        <MenuPopover><MenuList>
                          <MenuItem disabled={locked()} onClick={async () => await confirmAsk(`Restart ${u.unit}?`, /^(docker|techomato-core|ssh|containerd)/.test(u.unit) ? 'Everything that uses it is cut off for a moment while it starts again.' : 'It is unavailable for a moment while it starts again.', 'Restart') && run(u, 'restart')}>Restart</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(u, 'reload')}>Reload configuration</MenuItem>
                          <MenuItem disabled={locked() || (start === 'enabled')} onClick={() => run(u, 'enable')}>Start at boot</MenuItem>
                          <MenuItem disabled={locked() || (start !== 'enabled')} onClick={() => run(u, 'disable')}>Don't start at boot</MenuItem>
                        </MenuList></MenuPopover>
                      </Menu>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
          {data && !list.length && <Text block style={{ padding: 16, color: tokens.colorNeutralForeground3 }}>No service matches "{q}".</Text>}
        </Card>
      )}
    </Page>
  )
}
