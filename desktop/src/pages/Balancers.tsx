import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input, Option, Switch,
  Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea,
  tokens,
} from '@fluentui/react-components'
import { Add20Regular, Delete20Regular, Edit20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { del, post, usePoll } from '../api'
import DnsChoice from './DnsChoice'
import ReachSelect, { type Reach, REACH } from './Reach'
import { Card, Empty, ErrorBar, Loading, confirmAsk, useAction, Hint, Page, locked, useShowItem } from '../ui'

type LB = { name: string; kind: string; domains: string[]; https: boolean; port: number; backends: string[]; health_path: string; sticky: boolean; rate_limit: number; rate_burst: number; reach?: Reach | ''; dns?: string }
const blank: LB = { name: '', kind: 'http', domains: [], https: true, port: 0, backends: [], health_path: '', sticky: false, rate_limit: 0, rate_burst: 0 }
const lines = (s: string) => s.split(/[\n,]/).map(x => x.trim()).filter(Boolean)

function Editor({ lb, onClose }: { lb: LB; onClose: (saved: boolean) => void }) {
  const [f, setF] = useState({ ...lb, domainsText: lb.domains.join('\n'), backendsText: lb.backends.join('\n') })
  const act = useAction()
  const save = async () => {
    const body: LB = { ...f, domains: lines(f.domainsText), backends: lines(f.backendsText), port: +f.port || 0, rate_limit: +f.rate_limit || 0, rate_burst: +f.rate_burst || 0 }
    if (await act('Load balancer saved', () => post('/api/lb', body))) onClose(true)
  }
  const http = f.kind === 'http'
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 560 }}>
        <DialogBody>
          <DialogTitle>{lb.name ? `Edit ${lb.name}` : 'New load balancer'}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Name"><Input value={f.name} disabled={!!lb.name} onChange={(_, d) => setF({ ...f, name: d.value })} /></Field>
            <Field label="Type">
              <Dropdown value={http ? 'HTTP / WebSocket' : 'TCP'} selectedOptions={[f.kind]} onOptionSelect={(_, d) => setF({ ...f, kind: d.optionValue! })}>
                <Option value="http">HTTP / WebSocket</Option><Option value="tcp">TCP</Option>
              </Dropdown>
            </Field>
            {http
              ? <Field label="Domains" hint="One per line"><Textarea value={f.domainsText} onChange={(_, d) => setF({ ...f, domainsText: d.value })} /></Field>
              : <>
                <Field label="Port on this server"><Input type="number" value={String(f.port || '')} onChange={(_, d) => setF({ ...f, port: +d.value })} /></Field>
                <ReachSelect value={f.reach || 'both'} onChange={reach => setF({ ...f, reach })} />
                <Hint>Balancers on the same port share this choice.</Hint>
              </>}
            {http && lines(f.domainsText).length > 0 && <DnsChoice domains={lines(f.domainsText)} value={f.dns ?? ''} onChange={dns => setF({ ...f, dns })} />}
            <Field label="Backends" hint={http ? 'One per line, e.g. http://10.0.0.5:8080' : 'One per line, e.g. 10.0.0.5:5432'}>
              <Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} value={f.backendsText} onChange={(_, d) => setF({ ...f, backendsText: d.value })} />
            </Field>
            {http && <>
              <Switch label="HTTPS with an automatic certificate" checked={f.https} onChange={(_, d) => setF({ ...f, https: d.checked })} />
              <Field label="Health check path" hint="Backends failing this path are taken out of rotation"><Input value={f.health_path} onChange={(_, d) => setF({ ...f, health_path: d.value })} placeholder="/health" /></Field>
              <Switch label="Sticky sessions (same visitor, same backend)" checked={f.sticky} onChange={(_, d) => setF({ ...f, sticky: d.checked })} />
              <div style={{ display: 'flex', gap: 8 }}>
                <Field label="Rate limit (requests/s per IP)" hint="0 = unlimited"><Input type="number" value={String(f.rate_limit)} onChange={(_, d) => setF({ ...f, rate_limit: +d.value })} /></Field>
                <Field label="Burst"><Input type="number" value={String(f.rate_burst)} onChange={(_, d) => setF({ ...f, rate_burst: +d.value })} /></Field>
              </div>
            </>}
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!f.name || !f.backendsText.trim())} onClick={save}>Save</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export default function Balancers() {
  const { data, error, loading, refresh } = usePoll<LB[]>('/api/lb', 15000)
  useShowItem(!!data)
  const metrics = usePoll<Record<string, any>>('/api/lb/metrics', 5000)
  const [edit, setEdit] = useState<LB | null>(null)
  const act = useAction()
  const add = <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setEdit(blank)}>New load balancer</Button>
  if (loading && !data) return <Page title="Load balancers" actions={add}><Loading /></Page>
  return (
    <Page title="Load balancers" actions={add}>
      <ErrorBar error={error} onRetry={refresh} />
      <Hint style={{ marginBottom: 12 }}>Spread traffic across other servers, VMs or containers. Apps already balance across their own replicas.</Hint>
      {!data?.length ? <Empty title="No load balancers">Create one to route a domain or a TCP port to several backends with health checks and failover.</Empty> : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Load balancers">
            <TableHeader><TableRow>
              <TableHeaderCell>Name</TableHeaderCell><TableHeaderCell>Listens on</TableHeaderCell><TableHeaderCell>Backends</TableHeaderCell>
              <TableHeaderCell>Traffic (2xx / 4xx / 5xx)</TableHeaderCell><TableHeaderCell style={{ width: 90 }} />
            </TableRow></TableHeader>
            <TableBody>
              {data.map(lb => {
                const m = metrics.data?.[`lb-${lb.name}`]
                return (
                  <TableRow key={lb.name} data-item={lb.name}>
                    <TableCell>{lb.name} <Badge color="informative" appearance="outline">{lb.kind.toUpperCase()}</Badge></TableCell>
                    <TableCell>{lb.kind === 'tcp' ? `port ${lb.port} · ${REACH[lb.reach || 'both']}` : lb.domains.join(', ')}{lb.rate_limit > 0 && <Text size={200}> · {lb.rate_limit} req/s</Text>}</TableCell>
                    <TableCell>{lb.backends.join(', ')}</TableCell>
                    <TableCell>{m ? `${m['2xx']} / ${m['4xx']} / ${m['5xx']}` : '—'}</TableCell>
                    <TableCell>
                      <Button disabled={locked()} appearance="subtle" icon={<Edit20Regular />} aria-label="Edit" onClick={() => setEdit(lb)} />
                      <Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label="Delete" onClick={async () => { if (await confirmAsk(`Delete load balancer ${lb.name}?`)) { await act('Deleted', () => del(`/api/lb/${lb.name}`)); refresh() } }} />
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      {edit && <Editor lb={edit} onClose={saved => { setEdit(null); if (saved) refresh() }} />}
    </Page>
  )
}
