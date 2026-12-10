import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input,
  Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Option, Tab, TabList, Table, TableBody, TableCell, TableHeader,
  TableHeaderCell, TableRow, Text, Textarea,
  tokens,
} from '@fluentui/react-components'
import {
  Add20Regular, ArrowClockwise20Regular, ArrowDownload20Regular, BoxMultiple24Regular, Delete20Regular, DocumentText20Regular,
  MoreHorizontal20Regular, Pause20Regular, Play20Regular, RecordStop20Regular, WindowConsole20Regular,
} from '@fluentui/react-icons'
import { useState } from 'react'
import { del, openTerminal, post, usePoll } from '../api'
import { Compose, ContainerBackups, ImageUpdates, Registries } from './ContainerExtras'
import ReachSelect, { type Reach } from './Reach'
import { Card, Empty, ErrorBar, Hint, Loading, Output, Page, StatusDot, confirmAsk, useAction, locked, useShowItem } from '../ui'

// Docker prints strings, Podman prints arrays/objects for the same fields.
const names = (c: any) => (Array.isArray(c.Names) ? c.Names.join(', ') : c.Names ?? '')
const ports = (c: any) =>
  typeof c.Ports === 'string' ? c.Ports
    : (c.Ports ?? []).map((p: any) => `${p.host_ip || '0.0.0.0'}:${p.host_port}→${p.container_port}/${p.protocol}`).join(', ')
const lines = (s: string) => s.split('\n').map(x => x.trim()).filter(Boolean)

function CreateDialog({ engine, open, onClose }: { engine: string; open: boolean; onClose: (created: boolean) => void }) {
  const act = useAction()
  const [f, setF] = useState({ image: '', name: '', ports: '', env: '', volumes: '', restart: 'unless-stopped', cpus: '', memory: '', reach: 'both' as Reach })
  const [busy, setBusy] = useState(false)
  const set = (k: keyof typeof f) => (_: unknown, d: { value: string }) => setF({ ...f, [k]: d.value })
  const submit = async () => {
    setBusy(true)
    const ok = await act(`Started ${f.name || f.image}`, () => post(`/api/containers?engine=${engine}`, {
      ...f, ports: lines(f.ports), env: lines(f.env), volumes: lines(f.volumes),
    }))
    setBusy(false)
    if (ok) onClose(true)
  }
  return (
    <Dialog open={open} onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 560 }}>
        <DialogBody>
          <DialogTitle>New container</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Image" required hint="Pulled automatically if missing, e.g. nginx:latest"><Input value={f.image} onChange={set('image')} /></Field>
            <Field label="Name"><Input value={f.name} onChange={set('name')} /></Field>
            <Field label="Port mappings" hint="One per line, host:container — 8080:80"><Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} value={f.ports} onChange={set('ports')} /></Field>
            {f.ports.trim() && <ReachSelect label="Publish ports over" value={f.reach} onChange={reach => setF({ ...f, reach })} />}
            {f.ports.trim() && f.reach !== 'ipv4' && <Hint>From outside over IPv6, also add the outside port (8080 in 8080:80) under Network → Custom ports.</Hint>}
            <Field label="Environment variables" hint="One per line, KEY=value"><Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} value={f.env} onChange={set('env')} /></Field>
            <Field label="Volumes" hint="One per line, volume-or-path:/container/path"><Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} value={f.volumes} onChange={set('volumes')} /></Field>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 12 }}>
              <Field label="Restart policy">
                <Dropdown value={f.restart} selectedOptions={[f.restart]} onOptionSelect={(_, d) => setF({ ...f, restart: d.optionValue! })}>
                  {['no', 'on-failure', 'always', 'unless-stopped'].map(r => <Option key={r}>{r}</Option>)}
                </Dropdown>
              </Field>
              <Field label="CPU limit" hint="e.g. 1.5"><Input value={f.cpus} onChange={set('cpus')} /></Field>
              <Field label="Memory limit" hint="e.g. 512m"><Input value={f.memory} onChange={set('memory')} /></Field>
            </div>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!f.image || busy)} onClick={submit}>{busy ? 'Starting…' : 'Create and start'}</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function LogsDialog({ engine, id, onClose }: { engine: string; id: string | null; onClose: () => void }) {
  const logs = usePoll<string>(id ? `/api/containers/${encodeURIComponent(id)}/logs?engine=${engine}&tail=1000` : null, 3000)
  return (
    <Dialog open={!!id} onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: '90vw', width: 1000 }}>
        <DialogBody>
          <DialogTitle>Logs · {id?.slice(0, 12)}</DialogTitle>
          <DialogContent>
            <Output>
              {logs.error ?? (logs.data == null ? 'Loading…' : (typeof logs.data === 'string' ? logs.data : JSON.stringify(logs.data)) || 'No output yet.')}
              </Output>
          </DialogContent>
          <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function ContainerList({ engine }: { engine: string }) {
  const { data, error, loading, refresh } = usePoll(`/api/containers?engine=${engine}`, 4000)
  useShowItem(!!data)
  const act = useAction()
  const [create, setCreate] = useState(false)
  const [logs, setLogs] = useState<string | null>(null)
  const run = async (c: any, a: string) => {
    await act(`${a[0].toUpperCase() + a.slice(1)} ${names(c)}`, () => post(`/api/containers/${encodeURIComponent(c.ID)}/${a}?engine=${engine}`))
    refresh()
  }
  const stats = (c: any) => data?.stats?.find((s: any) => s.Name === names(c) || c.ID.startsWith(s.ID))
  const list: any[] = data?.containers ?? []

  return (
    <>
      <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
        <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setCreate(true)}>New container</Button>
        <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      </div>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : !list.length && !error ? (
        <Card><Empty icon={<BoxMultiple24Regular />} title="No containers yet">Create one from an image to get started.</Empty></Card>
      ) : !!list.length && (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Containers">
            <TableHeader>
              <TableRow>
                <TableHeaderCell>Name</TableHeaderCell>
                <TableHeaderCell>Image</TableHeaderCell>
                <TableHeaderCell>Status</TableHeaderCell>
                <TableHeaderCell>Ports</TableHeaderCell>
                <TableHeaderCell style={{ width: 160 }}>CPU · Memory</TableHeaderCell>
                <TableHeaderCell style={{ width: 140 }} />
              </TableRow>
            </TableHeader>
            <TableBody>
              {list.map(c => {
                const up = c.State === 'running'
                const st = stats(c)
                return (
                  <TableRow key={c.ID} data-item={names(c)}>
                    <TableCell><StatusDot ok={up} warn={c.State === 'paused'} /><Text weight="semibold">{names(c)}</Text></TableCell>
                    <TableCell>{c.Image}</TableCell>
                    <TableCell>{c.Status}</TableCell>
                    <TableCell><Text size={200}>{ports(c) || '—'}</Text></TableCell>
                    <TableCell><Text size={200}>{st ? `${st.CPUPerc ?? st.CPU} · ${st.MemUsage ?? ''}` : '—'}</Text></TableCell>
                    <TableCell>
                      {up
                        ? <Button disabled={locked()} appearance="subtle" icon={<RecordStop20Regular />} aria-label={`Stop ${names(c)}`} title="Stop" onClick={async () => await confirmAsk(`Stop ${names(c)}?`, 'Whatever it serves stops answering until you start it again.', 'Stop') && run(c, 'stop')} />
                        : <Button disabled={locked()} appearance="subtle" icon={<Play20Regular />} aria-label={`Start ${names(c)}`} title="Start" onClick={() => run(c, 'start')} />}
                      <Button appearance="subtle" icon={<DocumentText20Regular />} aria-label={`Logs for ${names(c)}`} title="Logs" onClick={() => setLogs(c.ID)} />
                      <Menu>
                        <MenuTrigger><Button appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`More actions for ${names(c)}`} /></MenuTrigger>
                        <MenuPopover>
                          <MenuList>
                            <MenuItem disabled={locked()} icon={<ArrowClockwise20Regular />} onClick={() => run(c, 'restart')}>Restart</MenuItem>
                            <MenuItem icon={<Pause20Regular />} disabled={locked() || (!up)} onClick={() => run(c, c.State === 'paused' ? 'unpause' : 'pause')}>{c.State === 'paused' ? 'Resume' : 'Pause'}</MenuItem>
                            <MenuItem icon={<WindowConsole20Regular />} disabled={!up} onClick={() => act('Terminal opened', () => openTerminal('container', c.ID, engine))}>Open terminal</MenuItem>
                            {engine === 'docker' && <MenuItem disabled={locked()} onClick={() => act('Updated to the latest image', () => post(`/api/containers/${c.ID}/update`))}>Update image</MenuItem>}
                            {engine === 'docker' && <MenuItem disabled={locked()} onClick={() => act('Backup saved', () => post(`/api/containers/${c.ID}/backup`))}>Back up</MenuItem>}
                            <MenuItem disabled={locked()} icon={<Delete20Regular />} onClick={async () => await confirmAsk(`Delete ${names(c)}?`, 'Data outside volumes is lost.') && run(c, 'remove')}>Delete</MenuItem>
                          </MenuList>
                        </MenuPopover>
                      </Menu>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      <CreateDialog engine={engine} open={create} onClose={c => { setCreate(false); if (c) refresh() }} />
      <LogsDialog engine={engine} id={logs} onClose={() => setLogs(null)} />
    </>
  )
}

function Images({ engine }: { engine: string }) {
  const { data, error, refresh } = usePoll<any[]>(`/api/images?engine=${engine}`, 0)
  const act = useAction()
  const [image, setImage] = useState('')
  const [busy, setBusy] = useState(false)
  const pull = async () => {
    setBusy(true)
    if (await act(`Pulled ${image}`, () => post(`/api/images?engine=${engine}`, { image }))) setImage('')
    setBusy(false)
    refresh()
  }
  return (
    <>
      <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
        <Input aria-label="Image to pull" placeholder="Image to pull, e.g. postgres:16" value={image} onChange={(_, d) => setImage(d.value)} style={{ width: 320 }} />
        <Button appearance="primary" icon={<ArrowDownload20Regular />} disabled={locked() || (!image || busy)} onClick={pull}>{busy ? 'Pulling…' : 'Pull'}</Button>
      </div>
      <ErrorBar error={error} onRetry={refresh} />
      <Card style={{ padding: 0 }}>
        <Table aria-label="Images">
          <TableHeader><TableRow>
            <TableHeaderCell>Repository</TableHeaderCell><TableHeaderCell>Tag</TableHeaderCell>
            <TableHeaderCell>Size</TableHeaderCell><TableHeaderCell>Created</TableHeaderCell><TableHeaderCell style={{ width: 60 }} />
          </TableRow></TableHeader>
          <TableBody>
            {(data ?? []).map((i: any) => (
              <TableRow key={i.ID ?? i.Id}>
                <TableCell>{i.Repository}</TableCell>
                <TableCell><Badge color="informative" appearance="tint">{i.Tag}</Badge></TableCell>
                <TableCell>{i.Size}</TableCell>
                <TableCell>{i.CreatedSince ?? i.CreatedAt}</TableCell>
                <TableCell>
                  <Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label="Delete image"
                    onClick={async () => { if (!await confirmAsk(`Delete image ${i.Repository ?? ''}:${i.Tag ?? ''}?`, 'Containers using it must be removed first. You can pull it again later.')) return; await act('Image deleted', () => del(`/api/images/${encodeURIComponent(i.ID ?? i.Id)}?engine=${engine}`)); refresh() }} />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>
    </>
  )
}

function Simple({ path, cols }: { path: string; cols: [string, string][] }) {
  const { data, error, refresh } = usePoll<any[]>(path, 0)
  return (
    <>
      <ErrorBar error={error} onRetry={refresh} />
      <Card style={{ padding: 0 }}>
        <Table>
          <TableHeader><TableRow>{cols.map(([l]) => <TableHeaderCell key={l}>{l}</TableHeaderCell>)}</TableRow></TableHeader>
          <TableBody>
            {(data ?? []).map((r, i) => <TableRow key={i}>{cols.map(([l, k]) => <TableCell key={l}>{String(r[k] ?? '—')}</TableCell>)}</TableRow>)}
          </TableBody>
        </Table>
      </Card>
    </>
  )
}

export default function Containers() {
  const engines = usePoll('/api/containers/engines', 0)
  const [engine, setEngine] = useState(() => { try { return localStorage.getItem('engine') || 'docker' } catch { return 'docker' } })
  const [tab, setTab] = useState('containers')
  const pick = (e: string) => { setEngine(e); try { localStorage.setItem('engine', e) } catch { /* ignore */ } }
  const version = engines.data?.[engine]
  return (
    <Page title="Containers" actions={
      <Dropdown aria-label="Container engine" value={engine === 'docker' ? 'Docker' : 'Podman'} selectedOptions={[engine]} onOptionSelect={(_, d) => pick(d.optionValue!)} style={{ minWidth: 160 }}>
        <Option value="docker" text="Docker">Docker {engines.data?.docker ? `· ${engines.data.docker}` : '· not installed'}</Option>
        <Option value="podman" text="Podman">Podman {engines.data?.podman ? `· ${engines.data.podman}` : '· not installed'}</Option>
      </Dropdown>
    }>
      {engines.data && !version && <ErrorBar error={`${engine} is not installed or not running on this server. Run "sudo techomato-setup" to install it.`} />}
      <TabList selectedValue={tab} onTabSelect={(_, d) => setTab(d.value as string)} style={{ marginBottom: 16 }}>
        <Tab value="containers">Containers</Tab><Tab value="images">Images</Tab><Tab value="volumes">Volumes</Tab><Tab value="networks">Networks</Tab><Tab value="compose">Compose</Tab><Tab value="registries">Registries</Tab><Tab value="updates">Updates</Tab><Tab value="backups">Backups</Tab>
      </TabList>
      {tab === 'containers' && <ContainerList key={engine} engine={engine} />}
      {tab === 'images' && <Images key={engine} engine={engine} />}
      {tab === 'compose' && <Compose />}
      {tab === 'registries' && <Registries />}
      {tab === 'updates' && <ImageUpdates />}
      {tab === 'backups' && <ContainerBackups />}
      {tab === 'volumes' && <Simple key={engine} path={`/api/volumes?engine=${engine}`} cols={[['Name', 'Name'], ['Driver', 'Driver'], ['Scope', 'Scope']]} />}
      {tab === 'networks' && <Simple key={engine} path={`/api/networks?engine=${engine}`} cols={[['Name', 'Name'], ['Driver', 'Driver'], ['Scope', 'Scope'], ['ID', 'ID']]} />}
    </Page>
  )
}
