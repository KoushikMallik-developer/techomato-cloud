import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, MessageBar, MessageBarBody,
  Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Spinner, Switch, Text, tokens,
} from '@fluentui/react-components'
import { useEffect, useState } from 'react'
import { ArrowDownload20Regular, Copy20Regular, Delete20Regular, DocumentText20Regular, MoreHorizontal20Regular } from '@fluentui/react-icons'
import { get, post, usePoll } from '../api'
import DnsChoice, { VpnSwitches } from './DnsChoice'
import ReachSelect, { type Reach, REACH } from './Reach'
import { Output, Card, ErrorBar, Grid, Loading, Page, Row, Section, confirmAsk, useAction, locked } from '../ui'

type Tpl = { id: string; name: string; category: string; description: string; port: number; domains: boolean; host_network: boolean; recording: boolean; vpn_capable?: boolean }
type Installed = { name: string; template: string; has_credentials?: boolean; domain: string; https: boolean; port: number; reach?: Reach | ''; recording?: boolean; state?: string; vpn_https?: boolean; dns_off?: boolean; vpn_only?: boolean; vpn_capable?: boolean; dns?: string; keep_days?: number; backup_recordings?: boolean }

// an older Core drops the setting silently, which would leave the service open
const checkVpnOnly = async (name: string, wanted: boolean) => {
  const now = (await get<{ installed: Installed[] }>('/api/catalog')).installed.find(i => i.name === name)
  if (!!now?.vpn_only !== wanted) throw new Error('This server runs an older Techomato Core without VPN only: the service is NOT protected. Update Core first.')
}

/** The setup a VPN-only service needs. */
function VpnHelp({ domain, https, required, manual }: { domain: string; https: boolean; required: boolean; manual: boolean }) {
  if (required && !domain) return <MessageBar intent="warning"><MessageBarBody>This service works only over HTTPS: enter a domain above to make it VPN only.</MessageBarBody></MessageBar>
  return (
    <MessageBar intent="info"><MessageBarBody>
      <Text block weight="semibold">Setup</Text>
      <ol style={{ margin: '6px 0', paddingLeft: 20 }}>
        <li>Set up the VPN under <b>Network → VPN</b> and add each phone or laptop there.</li>
        {domain
          ? <li>Give {domain} an <b>A record</b> to <b>10.88.0.1</b>, Cloudflare proxy <b>DNS only</b>{!manual && ' (automatic DNS, if on, does this for you)'}, and delete other A or AAAA records of that name.</li>
          : <li>No DNS record is needed without a domain.</li>}
        <li>Switch the VPN on and open <b>{https && domain ? 'https' : 'http'}://{domain || '10.88.0.1:port'}</b>.</li>
        <li>Switch the VPN off and check that it no longer opens.</li>
      </ol>
    </MessageBarBody></MessageBar>
  )
}

const STATE_COLOR: Record<string, 'success' | 'warning' | 'danger' | 'informative'> = { running: 'success', unhealthy: 'warning', restarting: 'warning', 'partly running': 'warning', removed: 'danger' }

/** Passwords, tokens and keys of an installed service, hidden until asked for. */
function Credentials({ i, onClose }: { i: Installed; onClose: () => void }) {
  // get, not usePoll: usePoll keeps a copy of every answer on disk
  const [data, setData] = useState<{ label: string; value: string }[]>()
  const [error, setError] = useState<string>()
  useEffect(() => { get<{ label: string; value: string }[]>(`/api/compose/${i.name}/credentials`).then(setData, e => setError(String(e instanceof Error ? e.message : e))) }, [i.name])
  const act = useAction()
  const [show, setShow] = useState(false)
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 560 }}>
        <DialogBody>
          <DialogTitle>Credentials · {i.name}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 8 }}>
            <ErrorBar error={error} />
            {!data && !error && <Spinner size="tiny" />}
            {data && !data.length && <Text>This service has no generated passwords or keys: you create the account when you first open it.</Text>}
            {data?.map((c, n) => <Row key={n} k={c.label} mono v={<><span className="selectable" style={{ overflowWrap: 'anywhere' }}>{show ? c.value : '••••••••'}</span>
              <Button size="small" appearance="transparent" icon={<Copy20Regular />} aria-label={`Copy ${c.label}`} onClick={() => act(`Copied ${c.label}`, () => navigator.clipboard.writeText(c.value))} /></>} />)}
            {!!data?.length && <Text size={200}>These are the values the service was installed with. A password you changed inside the service is not shown here.</Text>}
          </DialogContent>
          <DialogActions>
            {!!data?.length && <Button onClick={() => setShow(!show)}>{show ? 'Hide' : 'Show'}</Button>}
            <Button appearance="primary" onClick={onClose}>Close</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

/** The settings of an installed service that can still be changed. */
function Settings({ i, t, onClose }: { i: Installed; t: Tpl; onClose: (done: boolean) => void }) {
  const was = { domain: i.domain, https: i.https, port: i.port, reach: (i.reach || 'both') as Reach, dns: i.dns ?? '', vpn_only: !!i.vpn_only, vpn_https: !!i.vpn_https, dns_off: !!i.dns_off, keep_days: i.keep_days ?? 0, backup_recordings: !!i.backup_recordings }
  const [f, setF] = useState(was)
  const needsHttps = t.id === 'vaultwarden'
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const [note, setNote] = useState('')
  const save = async () => {
    setBusy(true); setError(undefined)
    // only what changed, so nothing else is rewritten
    const changed = Object.fromEntries(Object.entries({ ...f, domain: f.domain.trim().toLowerCase() }).filter(([k, v]) => was[k as keyof typeof was] !== v))
    try {
      const r = await post(`/api/catalog/${i.name}/settings`, changed)
      if ('vpn_only' in changed) await checkVpnOnly(i.name, f.vpn_only)
      if (r?.note) setNote(r.note); else onClose(true)
    } catch (e) { setError(String(e instanceof Error ? e.message : e)) }
    setBusy(false)
  }
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 520 }}>
        <DialogBody>
          <DialogTitle>Settings · {i.name}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <ErrorBar error={error} />
            {note ? <MessageBar intent="warning"><MessageBarBody>Saved. {note}</MessageBarBody></MessageBar> : <>
              {!t.host_network && <Field label="Port on this server"><Input type="number" value={String(f.port)} onChange={(_, d) => setF({ ...f, port: +d.value })} /></Field>}
              {t.domains && <Field label="Domain (optional)" hint="A DNS record you added for an old name stays until you delete it"><Input value={f.domain} onChange={(_, d) => setF({ ...f, domain: d.value })} placeholder={`${t.id}.example.com`} /></Field>}
              {t.vpn_capable && <Switch checked={f.vpn_only} onChange={(_, d) => setF({ ...f, vpn_only: d.checked, vpn_https: f.vpn_https || (needsHttps && d.checked) })} label="VPN only: open it only from devices connected to this server's VPN" />}
              {f.vpn_only && f.domain && <VpnSwitches required={needsHttps} https={f.vpn_https} onHttps={vpn_https => setF({ ...f, vpn_https })} manual={f.dns_off} onManual={dns_off => setF({ ...f, dns_off })} />}
              {f.vpn_only && <VpnHelp domain={f.domain.trim()} https={f.vpn_https} required={needsHttps} manual={f.dns_off} />}
              {was.vpn_only && !f.vpn_only && f.domain && <MessageBar intent="warning"><MessageBarBody>The DNS record still points to 10.88.0.1. Choose a record below, or change it yourself at your DNS provider.</MessageBarBody></MessageBar>}
              {f.domain && !f.vpn_only && <Switch checked={f.https} onChange={(_, d) => setF({ ...f, https: d.checked })} label="Automatic HTTPS (Let's Encrypt)" />}
              {f.domain && !f.vpn_only && <DnsChoice domains={[f.domain.trim()]} value={f.dns} onChange={dns => setF(x => ({ ...x, dns }))} />}
              {!t.host_network && !f.vpn_only && <ReachSelect value={f.reach} onChange={reach => setF({ ...f, reach })} />}
              {i.recording && <>
                <Field label="Delete recordings after (days)" hint="0 keeps them until you delete them"><Input type="number" min={0} value={String(f.keep_days)} onChange={(_, d) => setF({ ...f, keep_days: Number(d.value) || 0 })} /></Field>
                <Switch checked={f.backup_recordings} onChange={(_, d) => setF({ ...f, backup_recordings: d.checked })} label="Include recordings in backups" />
              </>}
              <Text size={200}>The service restarts if its address or port changes; data and passwords stay. Other options (environment variables, versions, volumes) are in Containers → Compose.</Text>
            </>}
          </DialogContent>
          <DialogActions>
            {note ? <Button appearance="primary" onClick={() => onClose(true)}>Done</Button> : <>
              <Button onClick={() => onClose(false)}>Cancel</Button>
              <Button appearance="primary" disabled={locked() || (busy || JSON.stringify(f) === JSON.stringify(was))} icon={busy ? <Spinner size="tiny" /> : undefined} onClick={save}>{busy ? 'Saving…' : 'Save'}</Button>
            </>}
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function InstalledApp({ i, t, title, onChange }: { i: Installed; t?: Tpl; title: string; onChange: () => void }) {
  const [open, setOpen] = useState<'settings' | 'credentials' | null>(null)
  const [logs, setLogs] = useState<string | null>(null)
  const act = useAction()
  const [busy, setBusy] = useState(false)
  const run = async (a: string, done: string) => { setBusy(true); await act(`${i.name} ${done}`, () => post(`/api/compose/${i.name}/${a}`)); setBusy(false); onChange() }
  const state = i.state ?? 'unknown'
  const port = i.template === 'homeassistant' ? 8123 : i.template === 'livekit' ? 7880 : i.port
  return (
    <div style={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', gap: 12, padding: '8px 0', borderBottom: `1px solid ${tokens.colorNeutralStroke3}` }}>
      <div style={{ flexGrow: 1, minWidth: 220 }}>
        <Text block>{i.name} · {title}</Text>
        <Text size={200} block font="monospace" className="selectable" style={{ color: tokens.colorNeutralForeground3, overflowWrap: 'anywhere' }}>
          {i.domain ? `${(i.vpn_only ? i.vpn_https : i.https) ? 'https' : 'http'}://${i.domain}` : i.vpn_only ? `http://10.88.0.1:${port}` : `port ${port}`} · {i.vpn_only ? 'VPN only' : REACH[i.reach || 'both']}{i.recording ? ' · recording' : ''}
        </Text>
      </div>
      <Badge color={STATE_COLOR[state] ?? 'informative'} appearance="tint">{state === 'removed' ? 'containers removed' : state}</Badge>
      {busy && <Spinner size="tiny" />}
      {/* an older Core does not say, so keep the button */}
      {i.has_credentials !== false && <Button size="small" disabled={busy} onClick={() => setOpen('credentials')}>Credentials</Button>}
      {t && (t.domains || i.recording) && <Button size="small" disabled={locked() || (busy)} onClick={() => setOpen('settings')}>Settings</Button>}
      {open === 'credentials' && <Credentials i={i} onClose={() => setOpen(null)} />}
      {open === 'settings' && t && <Settings i={i} t={t} onClose={done => { setOpen(null); if (done) onChange() }} />}
      {state !== 'running' && state !== 'unhealthy' && <Button size="small" disabled={locked() || (busy)} onClick={() => run('up', 'started')}>Start</Button>}
      {state !== 'stopped' && state !== 'removed' && <Button size="small" disabled={locked() || (busy)} onClick={async () => await confirmAsk(`Stop ${i.name}?`, 'It stops answering until you start it again. Its data and passwords stay.', 'Stop') && run('stop', 'stopped')}>Stop</Button>}
      <Menu>
        <MenuTrigger><Button size="small" appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`More actions for ${i.name}`} disabled={busy} /></MenuTrigger>
        <MenuPopover><MenuList>
          <MenuItem icon={<DocumentText20Regular />} onClick={() => act('Logs', async () => setLogs(await get<string>(`/api/compose/${i.name}/logs`)))}>Logs</MenuItem>
          <MenuItem icon={<ArrowDownload20Regular />} disabled={locked()} onClick={() => run('update', 'updated to the latest images')}>Update to the latest version</MenuItem>
          <MenuItem icon={<Delete20Regular />} disabled={locked()} onClick={async () => { if (await confirmAsk(`Delete ${i.name}?`, `Its containers are removed. The files in /srv/apps/${i.name} are kept. Installing again with this name creates new passwords, which an app with a database will not accept for its old data.`)) run('delete', 'deleted') }}>Delete</MenuItem>
        </MenuList></MenuPopover>
      </Menu>
      {logs !== null && (
        <Dialog open onOpenChange={(_, d) => !d.open && setLogs(null)}>
          <DialogSurface style={{ maxWidth: 1000, width: '90vw' }}>
            <DialogBody><DialogTitle>{i.name} logs</DialogTitle><DialogContent><Output>{logs || 'No output yet.'}</Output></DialogContent>
              <DialogActions><Button appearance="primary" onClick={() => setLogs(null)}>Close</Button></DialogActions></DialogBody>
          </DialogSurface>
        </Dialog>
      )}
    </div>
  )
}

function Install({ t, onClose }: { t: Tpl; onClose: (done: boolean) => void }) {
  const [name, setName] = useState(t.id)
  const [domain, setDomain] = useState('')
  const [https, setHttps] = useState(true)
  const [port, setPort] = useState(String(t.port))
  const [reach, setReach] = useState<Reach>('both')
  const [dns, setDns] = useState('')
  const [recording, setRecording] = useState(false)
  const [vpnOnly, setVpnOnly] = useState(false)
  const [vpnHttps, setVpnHttps] = useState(false)
  const needsHttps = t.id === 'vaultwarden'
  const [dnsOff, setDnsOff] = useState(false)
  const [keep, setKeep] = useState('30')
  const [backup, setBackup] = useState(false)
  const choosable = !t.host_network || t.recording
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const [result, setResult] = useState<any>(null)
  const go = async () => {
    setBusy(true); setError(undefined)
    try {
      const done = await post(`/api/catalog/${t.id}`, { name, domain, https, port: +port, reach: choosable ? reach : '', dns: domain ? dns : '', recording, keep_days: Number(keep) || 0, backup_recordings: backup, vpn_only: vpnOnly, vpn_https: vpnOnly && !!domain && (vpnHttps || needsHttps), dns_off: dnsOff })
      setResult(done) // first, so a failing check below doesn't hide the passwords
      if (vpnOnly) await checkVpnOnly(name, true)
    } catch (e) { setError(String(e instanceof Error ? e.message : e)) }
    setBusy(false)
  }
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(!!result)}>
      <DialogSurface style={{ maxWidth: 520 }}>
        <DialogBody>
          <DialogTitle>{result ? `${t.name} is starting` : `Install ${t.name}`}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <ErrorBar error={error} />
            {result ? <>
              <Row k="Open" v={result.url} mono />
              {result.url_ipv6 && <Row k="Over IPv6" v={result.url_ipv6} mono />}
              <Row k="Data folder" v={result.data} mono />
              {Object.entries(result.credentials).map(([k, v]) => <Row key={k} k={k} v={v as string} mono />)}
              {!!Object.keys(result.credentials).length && <Text size={200}>You can see and copy these later with Credentials under Installed.</Text>}
              <MessageBar intent="info"><MessageBarBody>{result.notes} The image downloads first, so give it a minute.</MessageBarBody></MessageBar>
            </> : <>
              <Field label="Name" hint="Lowercase letters, digits and dashes"><Input value={name} onChange={(_, d) => setName(d.value.toLowerCase())} /></Field>
              {t.domains ? <>
                {!t.host_network && <Field label="Port on this server" hint="Reach it at http://<server-ip>:port on your network or VPN"><Input type="number" value={port} onChange={(_, d) => setPort(d.value)} /></Field>}
                <Field label="Domain (optional)" hint={`Point ${reach === 'ipv6' ? 'an AAAA record' : reach === 'ipv4' ? 'an A record' : 'A and/or AAAA records'} at this server first`}><Input value={domain} onChange={(_, d) => setDomain(d.value)} placeholder={`${t.id}.example.com`} /></Field>
                {t.vpn_capable && <Switch checked={vpnOnly} onChange={(_, d) => setVpnOnly(d.checked)} label="VPN only: open it only from devices connected to this server's VPN" />}
                {vpnOnly && domain && <VpnSwitches required={needsHttps} https={vpnHttps || needsHttps} onHttps={setVpnHttps} manual={dnsOff} onManual={setDnsOff} />}
                {vpnOnly && <VpnHelp domain={domain.trim()} https={vpnHttps || needsHttps} required={needsHttps} manual={dnsOff} />}
                {domain && !vpnOnly && <Switch checked={https} onChange={(_, d) => setHttps(d.checked)} label="Automatic HTTPS (Let's Encrypt)" />}
                {domain && !vpnOnly && <DnsChoice domains={[domain]} value={dns} onChange={setDns} />}
              </> : <Text size={200}>Runs on the host network on port {t.port}, on IPv4 and IPv6. Open the port under Network → Custom ports to choose which.</Text>}
              {choosable && !vpnOnly && <ReachSelect value={reach} onChange={setReach} />}
              {t.recording && <>
                <Switch checked={recording} onChange={(_, d) => setRecording(d.checked)} label="Recording (adds LiveKit Egress and Redis; plan for 4 CPU cores and 4 GB more)" />
                {recording && <>
                  <Field label="Delete recordings after (days)" hint="0 keeps them until you delete them"><Input type="number" min={0} value={keep} onChange={(_, d) => setKeep(d.value)} /></Field>
                  <Switch checked={backup} onChange={(_, d) => setBackup(d.checked)} label="Include recordings in backups" />
                  <Text size={200}>Record people only with their consent, and limit who can open the recordings folder.</Text>
                </>}
              </>}
            </>}
          </DialogContent>
          <DialogActions>
            {result ? <Button appearance="primary" onClick={() => onClose(true)}>Done</Button> : <>
              <Button onClick={() => onClose(false)}>Cancel</Button>
              <Button appearance="primary" disabled={locked() || (!name || busy)} icon={busy ? <Spinner size="tiny" /> : undefined} onClick={go}>{busy ? 'Installing…' : 'Install'}</Button>
            </>}
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export default function Catalog() {
  const { data, error, loading, refresh } = usePoll<{ templates: Tpl[]; installed: Installed[] }>('/api/catalog', 10000)
  const [pick, setPick] = useState<Tpl | null>(null)
  if (loading && !data) return <Page title="App catalog"><Loading /></Page>
  const installed = data?.installed ?? []
  const byId = Object.fromEntries((data?.templates ?? []).map(t => [t.id, t]))
  return (
    <Page title="App catalog">
      <ErrorBar error={error} onRetry={refresh} />
      <Text block style={{ color: tokens.colorNeutralForeground3, marginBottom: 12 }}>
        Install popular self-hosted services in one click. Start or stop each under Installed below; its ⋯ menu shows the logs, updates it or deletes it. Data lives in /srv/apps, which the default backup covers.
      </Text>
      <Grid min={280}>
        {(data?.templates ?? []).map(t => {
          const count = installed.filter(i => i.template === t.id).length
          return (
            <Card key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Text weight="semibold" size={400} style={{ flexGrow: 1 }}>{t.name}</Text>
                <Badge appearance="outline" color="informative">{t.category}</Badge>
              </div>
              <Text size={200} style={{ color: tokens.colorNeutralForeground2, flexGrow: 1 }}>{t.description}</Text>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 6 }}>
                {count > 0 && <Badge color="informative" appearance="tint">installed{count > 1 ? ` ×${count}` : ''}</Badge>}
                <span style={{ flexGrow: 1 }} />
                <Button onClick={() => setPick(t)}>{count ? 'Install another' : 'Install'}</Button>
              </div>
            </Card>
          )
        })}
      </Grid>
      {!!installed.length && <>
        <Section>Installed</Section>
        <Card>
          {installed.map(i => <InstalledApp key={i.name} i={i} t={byId[i.template]} title={byId[i.template]?.name ?? i.template} onChange={refresh} />)}
        </Card>
      </>}
      {pick && <Install t={pick} onClose={done => { setPick(null); if (done) refresh() }} />}
    </Page>
  )
}
