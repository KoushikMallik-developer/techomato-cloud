import {
  Badge, Button, Checkbox, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, Switch, Table,
  TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Add20Regular, Copy20Regular, Delete20Regular, Edit20Regular, Key20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { del, post, usePoll } from '../api'
import ReachSelect, { type Reach, Ipv6Address } from './Reach'
import { Card, Hint, Page, Row, StatusDot, confirmAsk, promptAsk, useAction, locked } from '../ui'

type Share = { name: string; path: string; read_only: boolean; nfs: boolean; nfs_clients: string; smb: boolean; smb_users: string[] }
const blank: Share = { name: '', path: '/srv/', read_only: false, nfs: false, nfs_clients: '', smb: true, smb_users: [] }

function ShareEditor({ share, onClose }: { share: Share; onClose: (saved: boolean) => void }) {
  const [f, setF] = useState({ ...share, users: share.smb_users.join(', ') })
  const act = useAction()
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 520 }}>
        <DialogBody>
          <DialogTitle>{share.name ? `Edit ${share.name}` : 'New share'}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Name"><Input value={f.name} disabled={!!share.name} onChange={(_, d) => setF({ ...f, name: d.value })} /></Field>
            <Field label="Folder"><Input value={f.path} onChange={(_, d) => setF({ ...f, path: d.value })} /></Field>
            <Checkbox label="Read only" checked={f.read_only} onChange={(_, d) => setF({ ...f, read_only: !!d.checked })} />
            <Switch label="Windows / macOS sharing (SMB)" checked={f.smb} onChange={(_, d) => setF({ ...f, smb: d.checked })} />
            {f.smb && <Field label="Allowed Ubuntu users" hint="Comma separated. Leave empty for guest access. Each user needs an SMB password."><Input value={f.users} onChange={(_, d) => setF({ ...f, users: d.value })} /></Field>}
            <Switch label="Linux sharing (NFS)" checked={f.nfs} onChange={(_, d) => setF({ ...f, nfs: d.checked })} />
            {f.nfs && <Field label="Allowed clients" hint="* for anyone, or an IP / network like 192.168.1.0/24"><Input value={f.nfs_clients} onChange={(_, d) => setF({ ...f, nfs_clients: d.value })} /></Field>}
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!f.name || !f.path)} onClick={async () => {
              const body = { ...f, smb_users: f.users.split(',').map(x => x.trim()).filter(Boolean) }
              if (await act('Share saved', () => post('/api/shares', body))) onClose(true)
            }}>Save</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export function Shares() {
  const { data, refresh } = usePoll<Share[]>('/api/shares', 0)
  const [edit, setEdit] = useState<Share | null>(null)
  const act = useAction()
  const smbPassword = async () => {
    const user = await promptAsk('Ubuntu username to give an SMB password')
    if (!user) return
    const pass = await promptAsk(`New SMB password for ${user} (8+ characters)`, '', 'Set password')
    if (pass) act('SMB password set', () => post('/api/shares/smb-password', { username: user, password: pass }))
  }
  return (
    <Page title="File shares">
      <div style={{ display: 'flex', gap: 8, marginBottom: 8 }}>
        <Text style={{ flexGrow: 1, color: tokens.colorNeutralForeground3 }}>Share folders with computers on your network or VPN. On Windows open \\server-ip\name; on Linux mount server-ip:/folder.</Text>
        <Button disabled={locked()} icon={<Key20Regular />} onClick={smbPassword} style={{ flexShrink: 0 }}>SMB password</Button>
        <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setEdit(blank)} style={{ flexShrink: 0 }}>New share</Button>
      </div>
      <Ipv6Address />
      {!!data?.length && (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Shares" size="small">
            <TableHeader><TableRow><TableHeaderCell>Name</TableHeaderCell><TableHeaderCell>Folder</TableHeaderCell><TableHeaderCell>Protocols</TableHeaderCell><TableHeaderCell>Access</TableHeaderCell><TableHeaderCell style={{ width: 90 }} /></TableRow></TableHeader>
            <TableBody>
              {data.map(s => (
                <TableRow key={s.name}>
                  <TableCell>{s.name}</TableCell><TableCell>{s.path}</TableCell>
                  <TableCell>{s.smb && <Badge color="informative" appearance="outline">SMB</Badge>} {s.nfs && <Badge color="informative" appearance="outline">NFS</Badge>}</TableCell>
                  <TableCell>{s.read_only ? 'Read only' : 'Read & write'}{s.smb && (s.smb_users.length ? ` · ${s.smb_users.join(', ')}` : ' · guests')}</TableCell>
                  <TableCell>
                    <Button disabled={locked()} appearance="subtle" icon={<Edit20Regular />} aria-label="Edit" onClick={() => setEdit(s)} />
                    <Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label="Delete" onClick={async () => { if (await confirmAsk(`Stop sharing ${s.name}?`, 'The folder and its files stay on disk.', 'Stop sharing')) { await act('Share removed', () => del(`/api/shares/${s.name}`)); refresh() } }} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
      {edit && <ShareEditor share={edit} onClose={saved => { setEdit(null); if (saved) refresh() }} />}
    </Page>
  )
}

export function ObjectStorage() {
  const { data, refresh } = usePoll('/api/s3', 15000)
  const act = useAction()
  const [path, setPath] = useState('/srv/objects')
  const [capacity, setCapacity] = useState('100G')
  const [reach, setReach] = useState<Reach>('both')
  const [key, setKey] = useState<any>(null)
  const newBucket = async () => {
    const name = await promptAsk('Bucket name: 3–63 lowercase letters, digits and dashes')
    if (name) { await act('Bucket created', () => post('/api/s3/buckets', { name, op: 'create' })); refresh() }
  }
  const newKey = async (bucket: string) => {
    const name = await promptAsk(`Name for a new access key to ${bucket}`, `${bucket}-key`, 'Create key')
    if (name) await act('Access key created', async () => { setKey(await post('/api/s3/keys', { name, bucket })); refresh() })
  }
  return (
    <Page title="Object storage (S3)">
      <Card>
        {!data?.enabled ? <>
          <Text block style={{ marginBottom: 12 }}>Run an S3-compatible object store on this server. Apps, backups and tools that speak S3 can use it.</Text>
          <div style={{ display: 'flex', gap: 8, alignItems: 'end' }}>
            <Field label="Store data in"><Input value={path} onChange={(_, d) => setPath(d.value)} /></Field>
            <Field label="Capacity"><Input value={capacity} onChange={(_, d) => setCapacity(d.value)} style={{ width: 100 }} /></Field>
            <ReachSelect value={reach} onChange={setReach} />
            <Button disabled={locked()} appearance="primary" onClick={async () => { await act('Object storage started', () => post('/api/s3', { path, capacity, reach })); refresh() }}>Turn on</Button>
          </div>
        </> : <>
          <Row k="Status" v={<><StatusDot ok={data.state === 'running'} />{data.state ?? 'container missing: Start recreates it (your buckets and files are kept)'}</>} />
          <div style={{ display: 'flex', gap: 8, margin: '4px 0 8px' }}>
            {data.state === 'running' ? <>
              <Button disabled={locked()} size="small" onClick={async () => { await act('Object storage restarted', () => post('/api/s3/restart')); refresh() }}>Restart</Button>
              <Button disabled={locked()} size="small" onClick={async () => { if (await confirmAsk('Stop object storage?', 'Apps and tools using S3 lose access until you start it again.', 'Stop')) { await act('Object storage stopped', () => post('/api/s3/stop')); refresh() } }}>Stop</Button>
            </> : <Button disabled={locked()} size="small" appearance="primary" onClick={async () => { await act('Object storage started', () => post('/api/s3/start')); refresh() }}>Start</Button>}
          </div>
          {data.endpoint && <Row k="Endpoint" v={data.endpoint} mono />}
          {data.endpoint_ipv6 && <Row k="Over IPv6" v={data.endpoint_ipv6} mono />}
          {data.endpoint_ipv6 && <Hint>From outside over IPv6, also add TCP {[...new Set([data.port || 3900, 3900])].join(' and ')} under Network → Custom ports and allow it in the router's IPv6 firewall.</Hint>}
          {/* saving the choice recreates the container, so not while it is stopped on purpose */}
          {data.state === 'running' && <ReachSelect value={data.reach || 'both'} onChange={async r => {
            if (!await confirmAsk('Change who can reach object storage?', 'It restarts once (a few seconds).', 'Change')) return
            await act('Saved', () => post('/api/s3', { path: data.path, port: data.port || 3900, reach: r })); refresh()
          }} />}
          <Row k="From apps" v={data.internal_endpoint} mono />
          <Row k="Region" v={<>{data.region} <Hint style={{ display: 'inline' }}>(enter this where an S3 tool asks for a region)</Hint></>} mono />
          <Row k="Data folder" v={data.path} mono />
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, margin: '12px 0 4px' }}>
            <Text weight="semibold" style={{ flexGrow: 1 }}>Buckets</Text>
            <Button disabled={locked()} size="small" icon={<Add20Regular />} onClick={newBucket}>New bucket</Button>
          </div>
          {data.buckets.map((b: string) => (
            <div key={b} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '4px 0' }}>
              <Text font="monospace" style={{ flexGrow: 1 }}>{b}</Text>
              <Button disabled={locked()} size="small" onClick={() => newKey(b)}>New access key</Button>
              <Button disabled={locked()} size="small" onClick={async () => { const q = await promptAsk(`Size limit for ${b}`, '10GiB', 'Set limit'); if (q) act('Quota set', () => post('/api/s3/buckets', { name: b, op: 'quota', max_size: q })) }}>Quota</Button>
              <Button disabled={locked()} size="small" appearance="subtle" icon={<Delete20Regular />} aria-label={`Delete bucket ${b}`} title="Delete" onClick={async () => { if (await confirmAsk(`Delete bucket ${b}?`, 'Only empty buckets can be deleted.')) { await act('Bucket deleted', () => post('/api/s3/buckets', { name: b, op: 'delete' })); refresh() } }} />
            </div>
          ))}
          {!!data.keys.length && <>
            <Text weight="semibold" block style={{ margin: '12px 0 4px' }}>Access keys</Text>
            {data.keys.map((k: string) => (
              <div key={k} style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Text font="monospace" style={{ flexGrow: 1 }}>{k}</Text>
                <Button disabled={locked()} size="small" appearance="subtle" icon={<Delete20Regular />} aria-label={`Delete key ${k}`} title="Delete" onClick={async () => { if (await confirmAsk(`Delete key ${k}?`, 'Apps and tools signing in with it lose access to its bucket.')) { await act('Key deleted', () => del(`/api/s3/keys/${k}`)); refresh() } }} />
              </div>
            ))}
          </>}
        </>}
      </Card>
      <Dialog open={!!key} onOpenChange={(_, d) => !d.open && setKey(null)}>
        <DialogSurface style={{ maxWidth: 520 }}>
          <DialogBody>
            <DialogTitle>Access key for {key?.bucket}</DialogTitle>
            <DialogContent>
              <Text block style={{ marginBottom: 8 }}>Copy the secret now — it is not shown again.</Text>
              {[['Access key', key?.access_key], ['Secret key', key?.secret_key]].map(([label, value]) => (
                <Row key={label} k={label!} mono v={<>{value} <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy the ${label!.toLowerCase()}`} title="Copy"
                  onClick={() => act(`${label} copied`, () => navigator.clipboard.writeText(value ?? ''))} /></>} />
              ))}
            </DialogContent>
            <DialogActions><Button appearance="primary" onClick={() => setKey(null)}>Done</Button></DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
    </Page>
  )
}
