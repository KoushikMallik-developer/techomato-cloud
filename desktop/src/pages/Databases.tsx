import {
  Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input, Menu, MenuDivider,
  MenuItem, MenuList, MenuPopover, MenuTrigger, Option, Switch, Text, tokens,
} from '@fluentui/react-components'
import {
  Add20Regular, ArrowClockwise20Regular, ArrowDownload20Regular, Copy20Regular, Database24Regular, Delete20Regular, DocumentText20Regular,
  MoreHorizontal20Regular, PersonAdd20Regular, Play20Regular, RecordStop20Regular,
} from '@fluentui/react-icons'
import { useState } from 'react'
import { api, bytes, get, post, usePoll } from '../api'
import { Card, Empty, ErrorBar, Grid, Loading, Output, Page, Row, StatusDot, ago, confirmAsk, promptAsk, useAction, Hint, locked, useShowItem } from '../ui'
import ReachSelect, { type Reach, useReachInfo } from './Reach'

type DbItem = {
  db: { name: string; engine: string; version: string; user: string; password: string; database: string; host_port: number; public: boolean; created: number; replication?: boolean; reach?: Reach | ''; require_tls?: boolean; vpn_only?: boolean }
  state: string; status: string; stats: string | null; internal_url: string; external_url: string | null; external_url_ipv6?: string | null; tls_cert?: string | null; versions: string[]
}
// an older Core drops the setting silently, which would leave the database as it was
const checkVpnOnly = async (name: string, wanted: boolean) => {
  const now = (await get<DbItem[]>('/api/databases')).find(d => d.db.name === name)
  if (!!now?.db.vpn_only !== wanted) throw new Error('This server runs an older Techomato Core without VPN only: nothing was protected. Update Core first.')
}
const VPN_HELP = 'First set up the VPN under Network → VPN and add each computer there. Then switch the VPN on and connect to 10.88.0.1 with the address shown on the database card. No DNS record or router rule for the database is needed.'

/** The same address in the form Node.js drivers accept with a self-signed certificate: `pg` rejects it on
 *  `sslmode=require`, `mysql2` ignores `ssl-mode` and connects unencrypted. */
const nodeUrl = (u: string) => u.replace('?sslmode=require', '?sslmode=no-verify').replace('?ssl-mode=REQUIRED', '?ssl={"rejectUnauthorized":false}')

/** Engine health: connections, size, activity, replication. */
function Health({ name, onClose }: { name: string; onClose: () => void }) {
  const { data, error } = usePoll<Record<string, any>>(`/api/databases/${name}/metrics`, 5000)
  const label = (k: string) => k.replace(/_/g, ' ').replace(/^\w/, c => c.toUpperCase())
  const show = (k: string, v: any) => k.endsWith('bytes') && typeof v === 'number' ? bytes(v) : Array.isArray(v) ? (v.join(' · ') || 'none') : v == null ? '—' : String(v)
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 560 }}><DialogBody>
        <DialogTitle>Health · {name}</DialogTitle>
        <DialogContent>
          <ErrorBar error={error} />
          {!data ? <Loading /> : Object.entries(data).map(([k, v]) => <Row key={k} k={label(k)} v={k === 'replica' ? (v ? `tc-db-${name}-replica (${v})` : 'none') : show(k, v)} />)}
        </DialogContent>
        <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
      </DialogBody></DialogSurface>
    </Dialog>
  )
}

const LABEL: Record<string, string> = { postgres: 'PostgreSQL', mysql: 'MySQL', mariadb: 'MariaDB', mongo: 'MongoDB', redis: 'Redis' }

function Create({ onClose }: { onClose: (ok: boolean) => void }) {
  const engines = usePoll<{ id: string; versions: string[]; port: number }[]>('/api/databases/engines', 0)
  const act = useAction()
  const [f, setF] = useState({ name: '', engine: 'postgres', version: '', expose: false, public: false, host_port: '', memory: '', reach: 'both' as Reach, require_tls: true, vpn_only: false })
  const eng = engines.data?.find(e => e.id === f.engine)
  const [busy, setBusy] = useState(false)
  const submit = async () => {
    setBusy(true)
    const published = f.expose || f.vpn_only
    const ok = await act(`Created ${f.name}`, async () => {
      await post('/api/databases', {
        name: f.name, engine: f.engine, version: f.version || undefined, memory: f.memory || undefined, vpn_only: f.vpn_only,
        host_port: published ? +(f.host_port || eng?.port || 0) : 0, public: !f.vpn_only && f.expose && f.public, reach: f.reach, require_tls: f.require_tls,
      })
      if (f.vpn_only) await checkVpnOnly(f.name, true)
    })
    setBusy(false)
    if (ok) onClose(true)
  }
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 520 }}>
        <DialogBody>
          <DialogTitle>New database</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Name" required><Input value={f.name} onChange={(_, d) => setF({ ...f, name: d.value.toLowerCase() })} /></Field>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
              <Field label="Engine">
                <Dropdown value={LABEL[f.engine]} selectedOptions={[f.engine]} onOptionSelect={(_, d) => setF({ ...f, engine: d.optionValue!, version: '' })}>
                  {Object.entries(LABEL).map(([k, v]) => <Option key={k} value={k}>{v}</Option>)}
                </Dropdown>
              </Field>
              <Field label="Version">
                <Dropdown value={f.version || eng?.versions[0] || ''} selectedOptions={[f.version || eng?.versions[0] || '']} onOptionSelect={(_, d) => setF({ ...f, version: d.optionValue! })}>
                  {eng?.versions.map(v => <Option key={v}>{v}</Option>)}
                </Dropdown>
              </Field>
            </div>
            <Field label="Memory limit" hint="Optional, e.g. 1g"><Input value={f.memory} onChange={(_, d) => setF({ ...f, memory: d.value })} /></Field>
            <Switch checked={f.vpn_only} onChange={(_, d) => setF({ ...f, vpn_only: d.checked })} label="VPN only: other computers connect only through this server's VPN" />
            {f.vpn_only && <>
              <Field label="Port"><Input type="number" value={f.host_port} placeholder={String(eng?.port ?? '')} onChange={(_, d) => setF({ ...f, host_port: d.value })} /></Field>
              <Text size={200}>{VPN_HELP}</Text>
            </>}
            {!f.vpn_only && <Switch checked={f.expose} onChange={(_, d) => setF({ ...f, expose: d.checked })} label="Reachable from this server's host (not only from apps)" />}
            {!f.vpn_only && f.expose && <>
              <Field label="Host port"><Input type="number" value={f.host_port} placeholder={String(eng?.port ?? '')} onChange={(_, d) => setF({ ...f, host_port: d.value })} /></Field>
              <Switch checked={f.public} onChange={(_, d) => setF({ ...f, public: d.checked })} label="Also from other computers (LAN, VPN and internet)" />
              {f.public && <ReachSelect value={f.reach} onChange={reach => setF({ ...f, reach })} />}
              {f.public && f.engine !== 'redis' && <Switch checked={f.require_tls} onChange={(_, d) => setF({ ...f, require_tls: d.checked })} label="Require encryption (apps on this server must use it too)" />}
              {f.public && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>Encryption (TLS) is available and the firewall opens this port. For the internet, also forward the port on your router. Safer: connect over the VPN instead.</Text>}
            </>}
            <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>Credentials are generated for you. Apps reach the database privately over the Techomato network.</Text>
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!f.name || busy)} onClick={submit}>{busy ? 'Creating…' : 'Create'}</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function Backups({ name, onClose }: { name: string; onClose: () => void }) {
  const { data, refresh } = usePoll<{ dir: string; files: { file: string; size: number }[] }>(`/api/databases/${name}/backups`, 0)
  const act = useAction()
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 560 }}>
        <DialogBody>
          <DialogTitle>Backups · {name}</DialogTitle>
          <DialogContent>
            <Button disabled={locked()} appearance="primary" icon={<ArrowDownload20Regular />} onClick={async () => { await act('Backup created', () => post(`/api/databases/${name}/backups`)); refresh() }}>Back up now</Button>
            <Hint style={{ margin: '8px 0' }}>Stored in {data?.dir}. To import a dump, copy it into that folder.</Hint>
            {data?.files.map(f => (
              <div key={f.file} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0' }}>
                <Text style={{ flexGrow: 1 }}>{ago(parseInt(f.file))} · {f.file}</Text>
                <Text size={200}>{bytes(f.size)}</Text>
                <Button disabled={locked()} size="small" onClick={async () => await confirmAsk(`Restore ${name} from ${f.file}?`, 'Current data is replaced.', 'Restore') && act('Restored', () => post(`/api/databases/${name}/restore`, { file: f.file }))}>Restore</Button>
              </div>
            ))}
            {!data?.files.length && <Text>No backups yet.</Text>}
          </DialogContent>
          <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export default function Databases() {
  const { data, error, loading, refresh } = usePoll<DbItem[]>('/api/databases', 5000)
  useShowItem(!!data)
  const act = useAction()
  const [create, setCreate] = useState(false)
  const [backups, setBackups] = useState<string | null>(null)
  const [logs, setLogs] = useState<string | null>(null)
  const [health, setHealth] = useState<string | null>(null)
  const [reveal, setReveal] = useState<string | null>(null)
  const [newUser, setNewUser] = useState<{ username: string; password: string } | null>(null)
  const logText = usePoll<string>(logs ? `/api/databases/${logs}/logs` : null, 4000)
  const run = async (n: string, a: string, label: string, body?: unknown) => { await act(label, () => post(`/api/databases/${n}/${a}`, body)); refresh() }
  const copy = (t: string) => act('Copied', () => navigator.clipboard.writeText(t))
  const reachInfo = useReachInfo(!!data?.some(d => d.db.public && d.db.host_port > 0))

  return (
    <Page title="Databases" actions={<>
      <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setCreate(true)}>New database</Button>
    </>}>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : !data?.length ? (
        <Card><Empty icon={<Database24Regular />} title="No databases">PostgreSQL, MySQL, MariaDB, MongoDB and Redis, ready in seconds.<Button appearance="primary" icon={<Add20Regular />} disabled={locked()} onClick={() => setCreate(true)} style={{ marginTop: 8 }}>New database</Button></Empty></Card>
      ) : (
        <Grid min={420}>
          {data.map(({ db, state, status, stats, internal_url, external_url, external_url_ipv6, tls_cert, versions }) => {
            const up = state === 'running'
            const shown = reveal === db.name
            const mask = (s: string) => shown ? s : s.replace(db.password, '••••••••')
            return (
              <Card key={db.name} item={db.name}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
                  <StatusDot ok={up} warn={state === 'restarting'} />
                  <Text weight="semibold" size={400} style={{ flexGrow: 1 }}>{db.name}</Text>
                  <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{LABEL[db.engine]} {db.version}</Text>
                  {up
                    ? <Button disabled={locked()} appearance="subtle" icon={<RecordStop20Regular />} aria-label={`Stop ${db.name}`} title="Stop" onClick={async () => await confirmAsk(`Stop ${db.name}?`, 'Apps that use this database lose it until you start it again.', 'Stop') && run(db.name, 'stop', 'Stopped')} />
                    : <Button disabled={locked()} appearance="subtle" icon={<Play20Regular />} aria-label={`Start ${db.name}`} title="Start" onClick={() => run(db.name, 'start', 'Started')} />}
                  <Menu>
                    <MenuTrigger><Button appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`More actions for ${db.name}`} /></MenuTrigger>
                    <MenuPopover><MenuList>
                      <MenuItem disabled={locked()} icon={<ArrowClockwise20Regular />} onClick={() => run(db.name, 'restart', 'Restarted')}>Restart</MenuItem>
                      <MenuItem icon={<ArrowDownload20Regular />} onClick={() => setBackups(db.name)}>Backups & restore…</MenuItem>
                      <MenuItem icon={<DocumentText20Regular />} onClick={() => setLogs(db.name)}>Logs</MenuItem>
                      <MenuItem onClick={() => setHealth(db.name)}>Health & replication</MenuItem>
                      <>
                        <MenuItem disabled={locked()} onClick={async () => await confirmAsk(`Add a read replica to ${db.name}?`, `A read-only copy that follows every change, reachable from apps at tc-db-${db.name}-replica. Use it for reports and read-heavy traffic.${['mysql', 'mariadb', 'mongo'].includes(db.engine) && !db.replication ? ' The database restarts once (a few seconds) to turn on replication.' : ''}`, 'Add replica') && run(db.name, 'replica', 'Replica created')}>Add read replica</MenuItem>
                        <MenuItem disabled={locked()} onClick={async () => { if (await confirmAsk(`Remove the read replica of ${db.name}?`, undefined, 'Remove')) { await act('Replica removed', () => api('DELETE', `/api/databases/${db.name}/replica`)); refresh() } }}>Remove read replica</MenuItem>
                      </>
                      {db.engine !== 'redis' && <MenuItem disabled={locked()} icon={<PersonAdd20Regular />} onClick={async () => {
                        const u = await promptAsk('New user name', '', 'Create user')
                        if (u) { try { setNewUser(await post(`/api/databases/${db.name}/users`, { username: u })) } catch (e) { act('Create user', () => Promise.reject(e)) } }
                      }}>Add user…</MenuItem>}
                      {/* PostgreSQL cannot change major version in place; offered only while it is down, to switch back */}
                      {(db.engine !== 'postgres' || state !== 'running') && versions.filter(v => v !== db.version).map(v => (
                        <MenuItem disabled={locked()} key={v} onClick={async () => await confirmAsk(`Switch ${db.name} to ${LABEL[db.engine]} ${v}?`, 'The container is recreated on the same data. Back up first: major-version changes can need a dump and restore.', 'Switch') && run(db.name, 'update', `Now on ${v}`, { version: v })}>Switch to version {v}</MenuItem>
                      ))}
                      <MenuDivider />
                      <MenuItem disabled={locked()} icon={<Delete20Regular />} onClick={async () => await confirmAsk(`Delete ${db.name}?`, 'The database and all its data are permanently removed.') && run(db.name, 'delete', 'Deleted')}>Delete</MenuItem>
                    </MenuList></MenuPopover>
                  </Menu>
                </div>
                <Row k="Status" v={status || state} />
                <Row k="Usage" v={stats ?? '—'} />
                <Row k="From apps" v={<>{mask(internal_url)} <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy the app address of ${db.name}`} title="Copy" onClick={() => copy(internal_url)} /></>} mono />
                {external_url && <Row k={db.public ? 'From other computers' : db.vpn_only ? 'Over the VPN' : 'From host'} v={<>{mask(external_url)} <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy the outside address of ${db.name}`} title="Copy" onClick={() => copy(external_url)} /></>} mono />}
                {([['Node.js apps', internal_url], ['Node.js, other computers', external_url]] as const).map(([k, u]) => db.public && u && nodeUrl(u) !== u &&
                  <Row key={k} k={k} v={<>{mask(nodeUrl(u))} <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy address for ${k}`} onClick={() => copy(nodeUrl(u))} /></>} mono />)}
                {external_url_ipv6 && <Row k="Over IPv6" v={<>{mask(external_url_ipv6)} <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy the IPv6 address of ${db.name}`} title="Copy" onClick={() => copy(external_url_ipv6)} /></>} mono />}
                {db.public && db.host_port > 0 && <ReachSelect info={reachInfo} value={db.reach || 'ipv4'} onChange={async reach => {
                  if (await confirmAsk(`Change who can reach ${db.name}?`, 'The database restarts once (a few seconds).', 'Change')) run(db.name, 'update', 'Saved', { reach })
                }} />}
                {db.public && (tls_cert
                  ? <Row k="Encryption" v={<>{db.engine === 'redis' || db.require_tls ? 'TLS required' : 'TLS optional'}, self-signed <Button size="small" appearance="transparent" onClick={() => copy(tls_cert)}>Copy certificate</Button>
                      {db.engine !== 'redis' && <Button disabled={locked()} size="small" appearance="transparent" onClick={async () => await confirmAsk(
                        db.require_tls ? `Allow unencrypted connections to ${db.name}?` : `Require encryption for ${db.name}?`,
                        db.require_tls ? 'The database restarts once (a few seconds). Programs may then send data and passwords unprotected.'
                          : 'The database restarts once (a few seconds). Programs that connect without encryption are refused, apps on this server included: update them with the new “From apps” address (Node.js apps: the “Node.js apps” one).',
                        db.require_tls ? 'Allow' : 'Require') && run(db.name, 'update', 'Saved', { require_tls: !db.require_tls })}>{db.require_tls ? 'Make optional' : 'Require'}</Button>}</>} />
                  : <Row k="Encryption" v={<>off <Button disabled={locked()} size="small" appearance="transparent" onClick={async () => await confirmAsk(`Encrypt connections to ${db.name}?`, 'The database restarts once (a few seconds) with a TLS certificate.', 'Encrypt') && run(db.name, 'update', 'Encryption on', {})}>Turn on</Button></>} />)}
                <Row k="Access" v={<>{db.vpn_only ? 'VPN only' : db.public ? 'other computers' : 'this server'} <Button disabled={locked()} size="small" appearance="transparent" onClick={async () => await confirmAsk(
                  db.vpn_only ? `Remove VPN only from ${db.name}?` : `Make ${db.name} VPN only?`,
                  db.vpn_only ? 'The database restarts once (a few seconds); a stopped one stays stopped. It is then reachable from apps and from this server only.'
                    : `The database restarts once (a few seconds).${db.public ? ' Computers that connect without the VPN are cut off.' : ''} ${VPN_HELP}`,
                  db.vpn_only ? 'Remove' : 'VPN only') && (await act('Saved', async () => {
                    await post(`/api/databases/${db.name}/update`, { vpn_only: !db.vpn_only })
                    await checkVpnOnly(db.name, !db.vpn_only)
                  }), refresh())}>{db.vpn_only ? 'Remove VPN only' : 'Make VPN only'}</Button></>} />
                <Button size="small" appearance="transparent" onClick={() => setReveal(shown ? null : db.name)} style={{ marginTop: 6 }}>{shown ? 'Hide password' : 'Show password'}</Button>
              </Card>
            )
          })}
        </Grid>
      )}
      {create && <Create onClose={ok => { setCreate(false); if (ok) refresh() }} />}
      {backups && <Backups name={backups} onClose={() => setBackups(null)} />}
      {health && <Health name={health} onClose={() => setHealth(null)} />}
      <Dialog open={!!logs} onOpenChange={(_, d) => !d.open && setLogs(null)}>
        <DialogSurface style={{ maxWidth: '90vw', width: 1000 }}><DialogBody>
          <DialogTitle>Logs · {logs}</DialogTitle>
          <DialogContent><Output>{typeof logText.data === 'string' ? logText.data : logText.error ?? 'Loading…'}</Output></DialogContent>
          <DialogActions><Button onClick={() => setLogs(null)}>Close</Button></DialogActions>
        </DialogBody></DialogSurface>
      </Dialog>
      <Dialog open={!!newUser} onOpenChange={(_, d) => !d.open && setNewUser(null)}>
        <DialogSurface style={{ maxWidth: 460 }}><DialogBody>
          <DialogTitle>User created</DialogTitle>
          <DialogContent>
            <Text block style={{ marginBottom: 8 }}>Save this password now — it is not shown again.</Text>
            <Row k="Username" v={newUser?.username} mono /><Row k="Password" v={newUser?.password} mono />
          </DialogContent>
          <DialogActions>
            <Button icon={<Copy20Regular />} onClick={() => newUser && copy(newUser.password)}>Copy password</Button>
            <Button appearance="primary" onClick={() => setNewUser(null)}>Done</Button>
          </DialogActions>
        </DialogBody></DialogSurface>
      </Dialog>
    </Page>
  )
}
