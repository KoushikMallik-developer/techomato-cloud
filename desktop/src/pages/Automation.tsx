import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input, Option, Switch,
  Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Add20Regular, Delete20Regular, Edit20Regular, Flash24Regular, Play20Regular } from '@fluentui/react-icons'
import { useEffect, useState } from 'react'
import { api, post, usePoll } from '../api'
import { Card, Empty, ErrorBar, Loading, Page, Section, ago, clickable, confirmAsk, useAction, Recipients, locked, exact, useSubPage } from '../ui'

type Task = {
  id: string; name: string; kind: string; target: string; every_minutes: number; threshold: number; webhook: string; enabled: boolean
  email: boolean; to?: string; url: string
  last_run: number; last_result: string; history: [number, boolean, string][]
}
const KIND: Record<string, { label: string; target?: string; source?: string; threshold?: boolean }> = {
  'backup': { label: 'Back up the server (Restic)' },
  'db-backup': { label: 'Back up a database', target: 'Database', source: '/api/databases' },
  'app-deploy': { label: 'Redeploy an app', target: 'App', source: '/api/apps' },
  'app-restart': { label: 'Restart an app', target: 'App', source: '/api/apps' },
  'vm-start': { label: 'Start a VM', target: 'VM', source: '/api/vms' },
  'vm-stop': { label: 'Shut down a VM', target: 'VM', source: '/api/vms' },
  'container-restart': { label: 'Restart a container', target: 'Container name' },
  'alert-cpu': { label: 'Alert when CPU is high', threshold: true },
  'alert-memory': { label: 'Alert when memory is high', threshold: true },
  'alert-disk': { label: 'Alert when disk is nearly full', threshold: true },
  'uptime': { label: 'Uptime check (website or API)' },
  'system-update': { label: 'Install Ubuntu updates (apt upgrade)' },
  'techomato-update': { label: 'Update Techomato Cloud' },
}
const EVERY: [number, string][] = [[1, 'Every minute'], [5, 'Every 5 minutes'], [15, 'Every 15 minutes'], [60, 'Every hour'], [360, 'Every 6 hours'], [720, 'Every 12 hours'], [1440, 'Every day'], [10080, 'Every week']]
export const everyLabel = (m: number) => EVERY.find(e => e[0] === m)?.[1] ?? `Every ${m} min`
const blank: Task = { id: '', name: '', kind: 'backup', target: '', every_minutes: 1440, threshold: 90, webhook: '', enabled: true, email: false, url: '', last_run: 0, last_result: '', history: [] }

function Editor({ task, onClose }: { task: Task; onClose: (ok: boolean) => void }) {
  const [t, setT] = useState(task)
  const k = KIND[t.kind]
  const targets = usePoll<any>(k.source ?? null, 0)
  const names: string[] = (Array.isArray(targets.data) ? targets.data : []).map((x: any) => x.name ?? x.db?.name).filter(Boolean)
  const act = useAction()
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 520 }}><DialogBody>
        <DialogTitle>{task.id ? 'Edit task' : 'New task'}</DialogTitle>
        <DialogContent style={{ display: 'grid', gap: 12 }}>
          <Field label="What"><Dropdown value={k.label} selectedOptions={[t.kind]} onOptionSelect={(_, d) => setT({ ...t, kind: d.optionValue!, target: '', every_minutes: d.optionValue!.startsWith('alert') || d.optionValue === 'uptime' ? 1 : t.every_minutes })}>
            {Object.entries(KIND).map(([id, v]) => <Option key={id} value={id}>{v.label}</Option>)}
          </Dropdown></Field>
          <Field label="Name" required><Input value={t.name} onChange={(_, d) => setT({ ...t, name: d.value })} placeholder={k.label} /></Field>
          {k.target && (k.source
            ? <Field label={k.target}><Dropdown value={t.target} selectedOptions={[t.target]} onOptionSelect={(_, d) => setT({ ...t, target: d.optionValue! })}>{names.map(n => <Option key={n}>{n}</Option>)}</Dropdown></Field>
            : <Field label={k.target}><Input value={t.target} onChange={(_, d) => setT({ ...t, target: d.value })} /></Field>)}
          {t.kind === 'uptime' && <Field label="URL" required hint="Alerts when it stops answering with a 2xx/3xx status, and when it recovers"><Input value={t.url} onChange={(_, d) => setT({ ...t, url: d.value })} placeholder="https://example.com/health" /></Field>}
          {k.threshold && <Field label="Threshold (%)"><Input type="number" value={String(t.threshold)} onChange={(_, d) => setT({ ...t, threshold: +d.value })} /></Field>}
          <Field label={k.threshold ? 'Check' : 'Run'}><Dropdown value={everyLabel(t.every_minutes)} selectedOptions={[String(t.every_minutes)]} onOptionSelect={(_, d) => setT({ ...t, every_minutes: +d.optionValue! })}>
            {EVERY.map(([m, l]) => <Option key={m} value={String(m)}>{l}</Option>)}
          </Dropdown></Field>
          <Field label="Webhook" hint="Optional. Receives a JSON POST on alerts and failures (Slack, Discord, ntfy…)"><Input value={t.webhook} onChange={(_, d) => setT({ ...t, webhook: d.value })} placeholder="https://…" /></Field>
          <Switch checked={t.email} onChange={(_, d) => setT({ ...t, email: d.checked })} label="Also email alerts and failures (set up in System → Email alerts)" />
          {t.email && <Recipients value={t.to ?? ''} onChange={v => setT(x => ({ ...x, to: v }))} fallback={t.kind.startsWith('app-') ? "the app's alert address, else System → Email alerts" : undefined} />}
          <Switch checked={t.enabled} onChange={(_, d) => setT({ ...t, enabled: d.checked })} label="Enabled" />
        </DialogContent>
        <DialogActions>
          <Button onClick={() => onClose(false)}>Cancel</Button>
          <Button appearance="primary" disabled={locked() || (!t.name || (!!k.target && !t.target) || (t.kind === 'uptime' && !t.url))} onClick={async () => (await act('Task saved', () => post('/api/tasks', t))) && onClose(true)}>Save</Button>
        </DialogActions>
      </DialogBody></DialogSurface>
    </Dialog>
  )
}

export default function Automation() {
  const { data, error, loading, refresh } = usePoll<{ tasks: Task[] }>('/api/tasks', 5000)
  const act = useAction()
  const [edit, setEdit] = useState<Task | null>(null)
  // #automation/new-<kind> (from Security's Schedule…) opens New task with that kind chosen
  const [sub, setSub] = useSubPage()
  useEffect(() => { if (sub.startsWith('new-')) { setEdit({ ...blank, kind: sub.slice(4), every_minutes: 1440 }); setSub('') } }, [sub])
  const [hist, setHist] = useState<Task | null>(null)
  const tasks = data?.tasks ?? []
  return (
    <Page title="Automation" actions={<Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setEdit(blank)}>New task</Button>}>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : !tasks.length ? (
        <Card><Empty icon={<Flash24Regular />} title="No scheduled tasks">Schedule backups, VM start/stop and restarts, or get alerted when CPU, memory or disk run high.</Empty></Card>
      ) : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Tasks">
            <TableHeader><TableRow>
              <TableHeaderCell>Task</TableHeaderCell><TableHeaderCell>Schedule</TableHeaderCell><TableHeaderCell>Last run</TableHeaderCell>
              <TableHeaderCell>Result</TableHeaderCell><TableHeaderCell style={{ width: 130 }} />
            </TableRow></TableHeader>
            <TableBody>
              {tasks.map(t => {
                const last = t.history[t.history.length - 1]
                return (
                  <TableRow key={t.id}>
                    <TableCell>
                      <Text weight="semibold" block>{t.name}{!t.enabled && <Badge color="informative" appearance="outline" style={{ marginLeft: 8 }}>paused</Badge>}</Text>
                      <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{KIND[t.kind]?.label}{t.target && ` · ${t.target}`}{t.url && ` · ${t.url}`}{KIND[t.kind]?.threshold && ` · ≥ ${t.threshold}%`}{t.email ? ` · emails ${t.to || 'default recipients'}` : ' · email off'}</Text>
                    </TableCell>
                    <TableCell>{everyLabel(t.every_minutes)}</TableCell>
                    <TableCell title={exact(t.last_run)}>{ago(t.last_run)}</TableCell>
                    <TableCell><span {...clickable(() => setHist(t))} aria-label={`Run history for ${t.name}`} style={{ cursor: 'default' }}>
                      {last ? <Badge appearance="tint" color={last[1] ? 'success' : t.kind.startsWith('alert') ? 'warning' : 'danger'}>{last[1] ? 'OK' : t.kind.startsWith('alert') ? 'Triggered' : 'Failed'}</Badge> : '—'}
                      <Text size={200} style={{ marginLeft: 6 }}>{t.last_result.slice(0, 60)}</Text>
                    </span></TableCell>
                    <TableCell>
                      <Button disabled={locked()} appearance="subtle" icon={<Play20Regular />} title="Run now" aria-label="Run now" onClick={() => act('Task started', () => post(`/api/tasks/${t.id}/run`)).then(refresh)} />
                      <Button disabled={locked()} appearance="subtle" icon={<Edit20Regular />} title="Edit" aria-label="Edit" onClick={() => setEdit(t)} />
                      <Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} title="Delete" aria-label="Delete" onClick={async () => await confirmAsk(`Delete task "${t.name}"?`) && act('Task deleted', () => api('DELETE', `/api/tasks/${t.id}`)).then(refresh)} />
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      {hist && <>
        <Section>History · {hist.name}</Section>
        <Card>
          {[...hist.history].reverse().map(([ts, ok, msg], i) => (
            <div key={i} style={{ display: 'flex', gap: 12, padding: '4px 0' }}>
              <Badge appearance="tint" color={ok ? 'success' : 'danger'}>{ok ? 'OK' : 'Fail'}</Badge>
              <Text size={200} style={{ width: 170 }}>{new Date(ts * 1000).toLocaleString()}</Text>
              <Text size={200} className="selectable">{msg}</Text>
            </div>
          ))}
          {!hist.history.length && <Text>No runs yet.</Text>}
        </Card>
      </>}
      {edit && <Editor task={edit} onClose={ok => { setEdit(null); if (ok) refresh() }} />}
    </Page>
  )
}
