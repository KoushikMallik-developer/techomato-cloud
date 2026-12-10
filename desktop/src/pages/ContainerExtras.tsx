import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, Menu, MenuItem, MenuList,
  MenuPopover, MenuTrigger, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea, tokens,
} from '@fluentui/react-components'
import { Add20Regular, Delete20Regular, MoreHorizontal20Regular } from '@fluentui/react-icons'
import { useEffect, useState } from 'react'
import { bytes, del, get, post, usePoll } from '../api'
import { Card, Empty, ErrorBar, Loading, Output, confirmAsk, useAction, locked } from '../ui'

const SAMPLE = `services:
  web:
    image: nginx:alpine
    ports:
      - "8081:80"
    restart: unless-stopped
`

function ComposeEditor({ name, onClose }: { name: string | null; onClose: (saved: boolean) => void }) {
  const [n, setN] = useState(name ?? '')
  const [content, setContent] = useState(name ? '' : SAMPLE)
  const [env, setEnv] = useState('')
  const act = useAction()
  useEffect(() => { if (name) get<string>(`/api/compose/${name}`).then(setContent, () => {}) }, [name])
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 820, width: '90vw' }}>
        <DialogBody>
          <DialogTitle>{name ? `Edit ${name}` : 'New compose project'}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Project name"><Input value={n} disabled={!!name} onChange={(_, d) => setN(d.value)} /></Field>
            <Field label="compose.yaml">
              <Textarea value={content} onChange={(_, d) => setContent(d.value)} textarea={{ style: { minHeight: '40vh', fontFamily: tokens.fontFamilyMonospace, fontSize: 12 } }} />
            </Field>
            <Field label=".env (optional)" hint={name ? 'Leave empty to keep the current .env' : 'KEY=value per line, kept private'}>
              <Textarea value={env} onChange={(_, d) => setEnv(d.value)} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace, fontSize: 12 } }} />
            </Field>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!n || !content.trim())} onClick={async () => {
              if (await act('Project deployed', () => post('/api/compose', { name: n, content, ...(env ? { env } : {}) }))) onClose(true)
            }}>Save & deploy</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export function Compose() {
  const { data, error, loading, refresh } = usePoll('/api/compose', 10000)
  const [edit, setEdit] = useState<string | null | undefined>(undefined)
  const [logs, setLogs] = useState<{ name: string; text: string } | null>(null)
  const act = useAction()
  const run = async (name: string, a: string) => { await act(`${name}: ${a}`, () => post(`/api/compose/${name}/${a}`)); refresh() }
  if (loading && !data) return <Loading />
  const managed: string[] = data?.managed ?? []
  const projects: any[] = data?.projects ?? []
  const names = Array.from(new Set([...managed, ...projects.map(p => p.Name)]))
  return (
    <>
      <ErrorBar error={error} onRetry={refresh} />
      <div style={{ display: 'flex', marginBottom: 8 }}>
        <Text style={{ flexGrow: 1, color: tokens.colorNeutralForeground3 }}>Multi-container stacks from a docker-compose file. Files live in /var/lib/techomato/compose.</Text>
        <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setEdit(null)}>New project</Button>
      </div>
      {!names.length ? <Empty title="No compose projects">Paste a compose file to run a stack — for example an app with its database and cache.</Empty> : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Compose projects">
            <TableHeader><TableRow><TableHeaderCell>Project</TableHeaderCell><TableHeaderCell>Status</TableHeaderCell><TableHeaderCell style={{ width: 60 }} /></TableRow></TableHeader>
            <TableBody>
              {names.map(n => {
                const p = projects.find(x => x.Name === n)
                const mine = managed.includes(n)
                return (
                  <TableRow key={n}>
                    <TableCell>{n} {!mine && <Badge color="informative" appearance="outline">external</Badge>}</TableCell>
                    <TableCell>{p?.Status ?? 'not running'}</TableCell>
                    <TableCell>
                      {mine && <Menu>
                        <MenuTrigger><Button appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label="Actions" /></MenuTrigger>
                        <MenuPopover><MenuList>
                          <MenuItem disabled={locked()} onClick={() => setEdit(n)}>Edit</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(n, 'up')}>Start</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(n, 'restart')}>Restart</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(n, 'down')}>Stop</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(n, 'update')}>Pull latest images</MenuItem>
                          <MenuItem onClick={() => act('Logs', async () => setLogs({ name: n, text: await get(`/api/compose/${n}/logs`) }))}>Logs</MenuItem>
                          <MenuItem disabled={locked()} onClick={async () => { if (await confirmAsk(`Delete ${n}?`, 'Containers are removed; named volumes are kept.')) run(n, 'delete') }}>Delete</MenuItem>
                        </MenuList></MenuPopover>
                      </Menu>}
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      {edit !== undefined && <ComposeEditor name={edit} onClose={saved => { setEdit(undefined); if (saved) refresh() }} />}
      <Dialog open={!!logs} onOpenChange={(_, d) => !d.open && setLogs(null)}>
        <DialogSurface style={{ maxWidth: 1000, width: '90vw' }}>
          <DialogBody><DialogTitle>{logs?.name} logs</DialogTitle><DialogContent><Output>{logs?.text}</Output></DialogContent>
            <DialogActions><Button onClick={() => setLogs(null)}>Close</Button></DialogActions></DialogBody>
        </DialogSurface>
      </Dialog>
    </>
  )
}

export function Registries() {
  const { data, refresh } = usePoll<string[]>('/api/registries', 0)
  const act = useAction()
  const [f, setF] = useState({ server: '', username: '', password: '' })
  return (
    <>
      <Card style={{ marginBottom: 8 }}>
        <Text block style={{ marginBottom: 8 }}>Sign in to private registries (GitHub, GitLab, Docker Hub, your own) so images and apps can pull from them.</Text>
        <div style={{ display: 'flex', gap: 8, alignItems: 'end', flexWrap: 'wrap' }}>
          <Field label="Registry"><Input value={f.server} onChange={(_, d) => setF({ ...f, server: d.value })} placeholder="ghcr.io" /></Field>
          <Field label="Username"><Input value={f.username} onChange={(_, d) => setF({ ...f, username: d.value })} /></Field>
          <Field label="Password or token"><Input type="password" value={f.password} onChange={(_, d) => setF({ ...f, password: d.value })} /></Field>
          <Button appearance="primary" disabled={locked() || (!f.server || !f.username || !f.password)} onClick={async () => { if (await act('Signed in', () => post('/api/registries', f))) setF({ server: '', username: '', password: '' }); refresh() }}>Sign in</Button>
        </div>
      </Card>
      {(data ?? []).map(r => (
        <Card key={r} style={{ display: 'flex', alignItems: 'center', marginBottom: 4 }}>
          <Text style={{ flexGrow: 1 }}>{r}</Text>
          <Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label={`Sign out of ${r}`} onClick={async () => { if (!await confirmAsk(`Sign out of ${r}?`, 'Private images from it cannot be pulled until you sign in again.', 'Sign out')) return; await act('Signed out', () => del(`/api/registries/${r}`)); refresh() }} />
        </Card>
      ))}
    </>
  )
}

export function ImageUpdates() {
  const [list, setList] = useState<any[] | null>(null)
  const [busy, setBusy] = useState(false)
  const act = useAction()
  const check = async () => { setBusy(true); await act('Checked for updates', async () => setList(await post('/api/container-updates'))); setBusy(false) }
  return (
    <>
      <Card style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
        <Text style={{ flexGrow: 1 }}>Pull the latest version of every running container's image and see which ones are out of date.</Text>
        <Button appearance="primary" disabled={locked() || (busy)} onClick={check}>{busy ? 'Checking…' : 'Check now'}</Button>
      </Card>
      {list && (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Image updates" size="small">
            <TableHeader><TableRow><TableHeaderCell>Container</TableHeaderCell><TableHeaderCell>Image</TableHeaderCell><TableHeaderCell>Status</TableHeaderCell><TableHeaderCell style={{ width: 120 }} /></TableRow></TableHeader>
            <TableBody>
              {list.map(c => (
                <TableRow key={c.container}>
                  <TableCell>{c.container}</TableCell><TableCell>{c.image}</TableCell>
                  <TableCell>{c.update ? <Badge color="brand">update available</Badge> : 'up to date'}</TableCell>
                  <TableCell>{c.update && <Button disabled={locked()} size="small" onClick={async () => { if (await act(`${c.container} updated`, () => post(`/api/containers/${c.container}/update`))) setList(list.map(x => x === c ? { ...x, update: false } : x)) }}>Update</Button>}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </>
  )
}

export function ContainerBackups() {
  const { data, refresh } = usePoll<any[]>('/api/container-backups', 0)
  const act = useAction()
  return (
    <>
      <Text block style={{ marginBottom: 8, color: tokens.colorNeutralForeground3 }}>Back up a container from its ⋯ menu. A backup holds its filesystem and named volumes, in /var/lib/techomato/container-backups (included in Restic backups).</Text>
      {!data?.length ? <Empty title="No container backups yet" /> : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Container backups" size="small">
            <TableHeader><TableRow><TableHeaderCell>Backup</TableHeaderCell><TableHeaderCell>Size</TableHeaderCell><TableHeaderCell>Contents</TableHeaderCell><TableHeaderCell style={{ width: 110 }} /></TableRow></TableHeader>
            <TableBody>
              {data.map(b => (
                <TableRow key={b.name}>
                  <TableCell>{b.name}</TableCell><TableCell>{bytes(b.size)}</TableCell>
                  <TableCell>{b.files.filter((f: string) => f.startsWith('volume-')).length} volume(s)</TableCell>
                  <TableCell><Button disabled={locked()} size="small" onClick={async () => {
                    if (await confirmAsk(`Restore ${b.name}?`, 'Loads the image and unpacks the backed-up data over its volumes. Files created since the backup are not removed. Containers using these volumes must be stopped. Then create a container from the image.', 'Restore'))
                      act('Restored', async () => { const r = await post(`/api/container-backups/${b.name}/restore`); await refresh(); return r })
                  }}>Restore</Button></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </>
  )
}
