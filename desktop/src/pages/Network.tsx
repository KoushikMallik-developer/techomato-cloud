import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input, MessageBar,
  MessageBarBody, Option, Select, Switch, Tab, TabList, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Add20Regular, Checkmark20Regular, Copy20Regular, Delete20Regular, Dismiss20Regular } from '@fluentui/react-icons'
import { useEffect, useState } from 'react'
import { api, bytes, del, post, usePoll } from '../api'
import { type DnsInfo, recordText } from './DnsChoice'
import { type Reach, REACH, reachWarning, Ipv6Address } from './Reach'
import { Card, ErrorBar, Grid, Loading, Output, Page, Row, Section, StatusDot, ago, confirmAsk, useAction, Hint, locked, QrCode } from '../ui'


const NAT: Record<string, string> = {
  none: 'This server has a public IP — ports 80 and 443 just need to be open.',
  nat: 'Behind a router, and the router has your public IP. Forward TCP 80 and 443 (and UDP 51820 for the VPN) on the router to this server.',
  nat_unverified: 'Behind a router. Forward TCP 80 and 443 (and UDP 51820 for the VPN) to this server. Turn on UPnP in the router so this check can also confirm the router has a real public IP; or compare the router\'s WAN IP with the public IP above yourself.',
  double_nat: 'Two routers: this router sits behind another one (often the ISP modem). Forward the ports on both, or put the modem in bridge mode, or use a Cloudflare Tunnel.',
  cgnat: 'Your provider uses carrier-grade NAT (the router\'s internet address is not your public IP), so port forwarding cannot work. Ask your ISP for a public IP, or use a Cloudflare Tunnel.',
  unknown: 'Could not determine how this server reaches the internet.',
}

type Mapping = { port: number; protocol: string; for: string; ok: boolean; error: string | null }
type RouterState = { enabled: boolean; ports: Mapping[]; ipv6: { port: number; protocol: string; for: string }[] }

function RouterPorts({ upnp, nat, ipv6, data, refresh }: { upnp: boolean; nat?: string; ipv6?: string | null; data?: RouterState; refresh: () => void }) {
  const act = useAction()
  const [busy, setBusy] = useState(false)
  const toggle = async (enabled: boolean) => {
    setBusy(true)
    await act(enabled ? 'Router ports opened' : 'Router ports closed', () => post('/api/router-ports', { enabled }))
    setBusy(false); refresh()
  }
  const ports = data?.enabled ? data.ports : []
  const failed = ports.filter(m => !m.ok).length
  // green only when every port is open and the router really has the public IP
  const status: ['success' | 'warning' | 'danger', string] | null = !ports.length ? null
    : failed ? ['danger', `${failed} of ${ports.length} ports failed`]
    : nat === 'nat' ? ['success', 'All ports open on the router']
    : nat === 'cgnat' ? ['warning', 'Ports open, but CGNAT blocks them']
    : nat === 'double_nat' ? ['warning', 'Ports open, but a second router is in front']
    : ['success', 'All ports open']
  return (
    <Card style={status?.[0] === 'success' ? { boxShadow: `inset 3px 0 0 ${tokens.colorPaletteGreenBorderActive}` } : undefined}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginBottom: 8, flexWrap: 'wrap' }}>
        <Text weight="semibold">Router port forwarding</Text>
        {status && <Badge color={status[0]} icon={status[0] === 'success' ? <Checkmark20Regular /> : undefined}>{status[1]}</Badge>}
      </div>
      <Switch disabled={locked() || busy || !data || (!upnp && !data.enabled)} checked={!!data?.enabled} onChange={(_, d) => toggle(d.checked)}
        label="Open ports on the router automatically (UPnP)" />
      <Hint style={{ marginTop: 4 }}>
        {upnp ? 'Forwards only what Techomato publishes: web (80, 443), the VPN, TCP load balancers, databases open to other computers and your custom ports. Renewed every 20 minutes.'
          : 'Your router did not answer over UPnP. Turn UPnP on in the router settings, then Test again, or forward the ports by hand.'}
      </Hint>
      {data?.ports.map(m => (
        <Row key={`${m.port}/${m.protocol}`} k={`${m.port}/${m.protocol} · ${m.for}`}
          v={<span style={{ color: m.ok ? tokens.colorPaletteGreenForeground1 : tokens.colorPaletteRedForeground1 }}><StatusDot ok={m.ok} bad={!m.ok} />{m.ok ? 'open' : m.error}</span>} />
      ))}
      {ipv6 && <>
        <Text weight="semibold" block style={{ marginTop: 12 }}>IPv6 (router firewall)</Text>
        <Hint>
          IPv6 needs no forwarding, but routers block incoming IPv6 by default and UPnP cannot open it. In the router's IPv6 firewall
          (Jio: Security → Firewall → IPv6 Firewall Rules → Add new) add an <b>Inbound</b>, <b>Allow Always</b> rule to destination <code>{ipv6}</code> for each port:
        </Hint>
        <Text size={200} block style={{ fontFamily: tokens.fontFamilyMonospace, marginTop: 4 }}>{data?.ipv6?.map(p => `${p.protocol} ${p.port} (${p.for})`).join(' · ')}</Text>
      </>}
    </Card>
  )
}

type Probed = { port: number; protocol: string; for: string; reachable: boolean | null; error: string | null }
type Outside = { ip: string | null; ip6?: string | null; ts: number; ports: Probed[]; ports6?: Probed[] } | null

/** The outside test's answers for one address family. `spare`: the other family reaches every port, so a block
 *  here (IPv4 behind CGNAT) is expected and shown calmly rather than as an alarm. */
function Family({ name, ip, ports, spare }: { name: string; ip?: string | null; ports: Probed[]; spare?: string }) {
  const tested = ports.filter(p => p.reachable !== null)
  const blocked = tested.filter(p => !p.reachable)
  return (
    <div style={{ marginTop: 12 }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, flexWrap: 'wrap' }}>
        <Text weight="semibold" size={200}>Over {name}</Text>
        {ip && tested.length > 0 && (blocked.length
          ? spare ? <Badge color="informative">Not used: {spare} reaches every port</Badge> : <Badge color="danger">Not reachable: {blocked.map(p => p.port).join(', ')}</Badge>
          : <Badge color="success" icon={<Checkmark20Regular />}>Reachable from the internet</Badge>)}
      </div>
      <Text size={200} block style={{ color: tokens.colorNeutralForeground3, wordBreak: 'break-all' }}>{ip ?? `This server has no public ${name} address.`}</Text>
      {ports.map(p => (
        <Row key={`${p.port}/${p.protocol}/${p.for}`} k={`${p.port}/${p.protocol} · ${p.for}`} v={p.reachable === null
          ? <span style={{ color: tokens.colorNeutralForeground3 }}>{p.error}</span>
          : <span style={{ color: p.reachable ? tokens.colorPaletteGreenForeground1 : spare ? tokens.colorNeutralForeground3 : tokens.colorPaletteRedForeground1 }}><StatusDot ok={p.reachable} bad={!p.reachable && !spare} />{p.reachable ? 'reachable' : 'not reachable'}</span>} />
      ))}
    </div>
  )
}

const allOpen = (ports?: Probed[]) => !!ports?.length && ports.every(p => p.reachable === true)

function OutsideTest() {
  const { data, refresh } = usePoll<Outside>('/api/reachability', 0)
  const act = useAction()
  const [busy, setBusy] = useState(false)
  const tested = [...data?.ports ?? [], ...data?.ports6 ?? []].filter(p => p.reachable !== null)
  const test = async () => {
    setBusy(true)
    await act('Test finished', () => post('/api/reachability', {}))
    setBusy(false); refresh()
  }
  return (
    <Card style={tested.length && tested.every(p => p.reachable) ? { boxShadow: `inset 3px 0 0 ${tokens.colorPaletteGreenBorderActive}` } : undefined}>
      <Text weight="semibold" block style={{ marginBottom: 8 }}>Test from the internet</Text>
      <Hint>
        Machines in other countries try to connect to every port Techomato publishes: check-host.net over IPv4, globalping.io over IPv6. This sends your server's public addresses to them.
        {' '}Port 80 and 443 only answer once an app is deployed.
      </Hint>
      {data && <>
        <Family name="IPv4" ip={data.ip} ports={data.ports} spare={allOpen(data.ports6) ? 'IPv6' : undefined} />
        <Family name="IPv6" ip={data.ip6} ports={data.ports6 ?? []} spare={allOpen(data.ports) ? 'IPv4' : undefined} />
      </>}
      <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 8 }}>
        <Button size="small" appearance={data ? 'secondary' : 'primary'} disabled={busy} onClick={test}>{busy ? 'Testing… (up to 30 s)' : data ? 'Test again' : 'Run test'}</Button>
        {data && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>Last test {ago(data.ts)}</Text>}
      </div>
    </Card>
  )
}

const CF_TOKENS = 'https://dash.cloudflare.com/profile/api-tokens'

/** Cloudflare API token:Techomato then creates each app's A/AAAA records and keeps them on this server's current addresses. */
function CloudflareDns({ onChange }: { onChange: () => void }) {
  const dns = usePoll<DnsInfo>('/api/dns', 0)
  const act = useAction()
  const [switching, setSwitching] = useState(false)
  const [token, setToken] = useState('')
  const errors = Object.entries(dns.data?.status ?? {}).filter(([, s]) => s !== 'ok')
  const done = () => { dns.refresh(); onChange() }
  return (
    <Card>
      <Text weight="semibold" block style={{ marginBottom: 8 }}>Automatic DNS (Cloudflare)</Text>
      <Text block style={{ marginBottom: 8 }}>Techomato creates each app's DNS record (the type chosen in the app's settings) and updates it within 5 minutes whenever this server's IP address changes.</Text>
      <Row k="Status" v={<><StatusDot ok={!!dns.data?.token} />{dns.data?.configured ? 'connected' : dns.data?.token ? 'token saved, records managed by you' : 'off'}</>} />
      {dns.data?.token && <Switch checked={dns.data.configured} disabled={locked() || switching} label="Create and update DNS records automatically" onChange={async (_, d) => { setSwitching(true); await act(d.checked ? 'Automatic updates on' : 'Automatic updates off', () => post('/api/dns', { auto: d.checked })); setSwitching(false); done() }} />}
      {dns.data?.token && !dns.data.configured && <Text block size={200}>Techomato changes no records. The token is still used for HTTPS certificates over the VPN.</Text>}
      <Row k="Server IPv4" v={dns.data?.ipv4 ?? 'none'} mono />
      <Row k="Server IPv6" v={dns.data?.ipv6 ?? 'none'} mono />
      {errors.map(([d, s]) => <MessageBar key={d} intent="error" style={{ marginTop: 8 }}><MessageBarBody><b>{d}</b>: {s}</MessageBarBody></MessageBar>)}
      <div style={{ display: 'flex', gap: 8, marginTop: 12 }}>
        <Input aria-label="Cloudflare API token" type="password" value={token} onChange={(_, d) => setToken(d.value)} placeholder={dns.data?.token ? 'Paste a new token to replace it' : 'Cloudflare API token'} style={{ flexGrow: 1 }} />
        <Button appearance="primary" disabled={locked() || (!token)} onClick={async () => { await act('Cloudflare connected', () => post('/api/dns', { token })); setToken(''); done() }}>Save</Button>
        {dns.data?.configured && <Button disabled={locked()} onClick={async () => { await act('DNS records updated', () => post('/api/dns/sync', {})); done() }}>Update now</Button>}
        {dns.data?.token && <Button disabled={locked()} onClick={async () => { if (!await confirmAsk('Remove the Cloudflare token?', 'Existing DNS records stay, but Techomato stops updating them when the IP changes. HTTPS over the VPN stops working at once, including a VPN only Vaultwarden. The web proxy restarts, so websites drop for a few seconds.', 'Remove')) return; await act('Token removed', () => post('/api/dns', { token: '' })); done() }}>Remove</Button>}
      </div>
      <Text block size={200} style={{ marginTop: 4 }}>Saving or removing the token restarts the web proxy: websites drop for a few seconds.</Text>
      {(!dns.data?.token || token) && <MessageBar intent="info" style={{ marginTop: 12 }}>
        <MessageBarBody>
          <Text weight="semibold" block>How to get the API token (2 minutes)</Text>
          <ol style={{ margin: '6px 0 0', paddingLeft: 20, lineHeight: 1.7 }}>
            <li>In a browser open <code>{CF_TOKENS}</code>{' '}
              <Button size="small" appearance="transparent" icon={<Copy20Regular />} onClick={() => act('Link copied', () => navigator.clipboard.writeText(CF_TOKENS))}>Copy link</Button>
              {' '}(or Cloudflare dashboard → profile icon at the top right → <b>My Profile</b> → <b>API Tokens</b>).</li>
            <li>Click <b>Create Token</b>.</li>
            <li>Next to the <b>Edit zone DNS</b> template click <b>Use template</b>.</li>
            <li>Under <b>Zone Resources</b> choose <b>Include</b> · <b>Specific zone</b> · <b>your domain</b>. Leave everything else as it is.</li>
            <li>Click <b>Continue to summary</b>, then <b>Create Token</b>.</li>
            <li>Click <b>Copy</b> next to the token (Cloudflare shows it only once), paste it in the box above and click <b>Save</b>.</li>
          </ol>
        </MessageBarBody>
      </MessageBar>}
    </Card>
  )
}

type CustomPort = { port: number; proto: string; note: string; reach?: Reach }

function CustomPorts({ conn, onChange }: { conn?: { nat?: string; public_ipv6?: string | null }; onChange: () => void }) {
  const list = usePoll<CustomPort[]>('/api/custom-ports', 0)
  const act = useAction()
  const [port, setPort] = useState('')
  const [proto, setProto] = useState('udp')
  const [note, setNote] = useState('')
  const [reach, setReach] = useState<Reach>('both')
  const changed = () => { list.refresh(); onChange() }
  const add = async () => {
    if (await act('Port opened', () => post('/api/custom-ports', { port: Number(port), proto, note, reach }))) { setPort(''); setNote('') }
    changed()
  }
  return (
    <Card>
      <Text weight="semibold" block style={{ marginBottom: 8 }}>Custom ports</Text>
      <Hint style={{ marginBottom: 8 }}>For services you run yourself, such as a call server in Compose. With Docker, publish the same number inside and outside (7000:7000). Opens the port in the firewall, and on the router when UPnP forwarding is on.</Hint>
      {list.data?.map(p => (
        <Row key={`${p.port}/${p.proto}`} k={`${p.port}/${p.proto.toUpperCase()} · ${REACH[p.reach || 'both']}${p.note ? ` · ${p.note}` : ''}`}
          v={<Button disabled={locked()} size="small" appearance="subtle" icon={<Delete20Regular />} aria-label={`Remove port ${p.port} ${p.proto}`}
            onClick={async () => { if (!await confirmAsk(`Close port ${p.port}/${p.proto.toUpperCase()}?`, 'Services using it stop being reachable.', 'Close')) return; await act('Port closed', () => del(`/api/custom-ports/${p.proto}/${p.port}`)); changed() }} />} />
      ))}
      <div style={{ display: 'flex', gap: 8, marginTop: 12, flexWrap: 'wrap' }}>
        <Input aria-label="Port number" type="number" min={1} max={65535} value={port} onChange={(_, d) => setPort(d.value)} placeholder="Port" style={{ width: 110 }} />
        <Select aria-label="Protocol" value={proto} onChange={(_, d) => setProto(d.value)}><option value="udp">UDP</option><option value="tcp">TCP</option></Select>
        <Select aria-label="Reachable over" value={reach} onChange={(_, d) => setReach(d.value as Reach)}>{Object.entries(REACH).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</Select>
        <Input aria-label="What it is for" value={note} onChange={(_, d) => setNote(d.value)} placeholder="What it is for" style={{ flexGrow: 1 }} />
        <Button appearance="primary" disabled={locked() || (!port)} onClick={add}>Add</Button>
      </div>
      {reachWarning(reach, conn) && <Hint style={{ marginTop: 6 }}>{reachWarning(reach, conn)}</Hint>}
    </Card>
  )
}

/** IPv6 inside Docker: containers see visitors' real IPv6 addresses and can reach IPv6 themselves. */
function ContainerIpv6() {
  const { data, refresh } = usePoll<{ containers: boolean; blocker: string | null }>('/api/ipv6', 0)
  const act = useAction()
  const [busy, setBusy] = useState(false)
  const enable = async () => {
    if (!await confirmAsk('Turn on IPv6 for containers?', 'Apps, databases and other containers lose their network for a few seconds while it is rebuilt. Do this when nothing is deploying. TCP load balancers set to IPv4 and IPv6, including ones made earlier, become reachable over IPv6 too: set any you want private to IPv4 only first. A container you published yourself that listens on IPv4 only stops answering over IPv6.', 'Turn on')) return
    setBusy(true)
    await act('IPv6 is on for containers', () => post('/api/ipv6', {}))
    setBusy(false); refresh()
  }
  return (
    <Card>
      <Text weight="semibold" block style={{ marginBottom: 8 }}>IPv6 for containers</Text>
      <Hint style={{ marginBottom: 8 }}>Lets apps see each visitor's real IPv6 address and connect to IPv6 services. On the shared network a custom port or public database opens containers by the port number <i>inside</i> them, so check what else listens on that number.</Hint>
      <Row k="Status" v={<><StatusDot ok={!!data?.containers} />{data ? data.containers ? 'on' : 'off' : '…'}</>} />
      {data && !data.containers && <>
        {data.blocker && <Hint style={{ marginTop: 6 }}>{data.blocker}.</Hint>}
        <Button appearance="primary" style={{ marginTop: 8 }} disabled={locked() || (busy || !!data.blocker)} onClick={enable}>{busy ? 'Turning on…' : 'Turn on'}</Button>
      </>}
    </Card>
  )
}

function Internet() {
  const proxy = usePoll('/api/proxy', 10000)
  const conn = usePoll('/api/connectivity', 0)
  const router = usePoll<RouterState>('/api/router-ports', 0)
  const autoForward = !!router.data?.enabled && router.data.ports.length > 0 && router.data.ports.every(m => m.ok)
  const tunnel = usePoll('/api/tunnel', 10000)
  const act = useAction()
  const [email, setEmail] = useState('')
  const [token, setToken] = useState('')
  useEffect(() => { if (proxy.data) setEmail(proxy.data.settings.acme_email) }, [proxy.data?.settings.acme_email]) // eslint-disable-line react-hooks/exhaustive-deps
  const c = conn.data
  return (
    <>
      <Grid min={360}>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Reverse proxy & HTTPS</Text>
          <Row k="Traefik" v={<><StatusDot ok={proxy.data?.proxy === 'running'} />{proxy.data?.proxy ?? 'not started (starts with your first app)'}</>} />
          <Field label="Let's Encrypt email" hint="Needed for HTTPS certificates; used for expiry notices" style={{ marginTop: 12 }}>
            <div style={{ display: 'flex', gap: 8 }}>
              <Input type="email" value={email} onChange={(_, d) => setEmail(d.value)} style={{ flexGrow: 1 }} placeholder="you@example.com" />
              <Button disabled={locked()} appearance="primary" onClick={async () => { await act('Proxy updated', () => post('/api/proxy', { acme_email: email })); proxy.refresh() }}>Save</Button>
            </div>
          </Field>
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Connectivity</Text>
          {!c ? <Loading /> : <>
            <Row k="Public IP" v={c.public_ip ?? 'offline'} mono />
            <Row k="Public IPv6" v={c.public_ipv6 ?? 'none'} mono={!!c.public_ipv6} />
            <Row k="Server IP" v={c.local_ip} mono />
            <Row k="Router's internet IP" v={c.router_ip ?? 'not reported (UPnP off)'} mono={!!c.router_ip} />
            <Row k="Network" v={c.nat === 'cgnat' ? <Badge color={c.public_ipv6 ? 'informative' : 'danger'}>{c.public_ipv6 ? 'CGNAT · use IPv6' : 'CGNAT'}</Badge> : c.nat === 'double_nat' ? <Badge color="warning">Two routers</Badge>
              : c.nat === 'nat' ? <Badge color="informative">Router has your public IP</Badge> : c.nat === 'nat_unverified' ? 'Router (not verified)' : c.nat === 'none' ? 'Direct' : 'Unknown'} />
            <Hint style={{ marginTop: 8 }}>{autoForward && (c.nat === 'nat' || c.nat === 'nat_unverified')
              ? 'Behind a router. Techomato forwards the ports for you (see Router port forwarding).' : NAT[c.nat]}</Hint>
            {c.public_ipv6 && <Hint style={{ marginTop: 6 }}>
              IPv6: this server has its own public address, so it can be reached directly{c.nat === 'cgnat' ? ' even though IPv4 cannot' : ''} once the router's IPv6 firewall allows the ports (see Router port forwarding). Use IPv6 for domains and the VPN.
            </Hint>}
            <Button size="small" style={{ marginTop: 8 }} onClick={conn.refresh}>Check again</Button>
          </>}
        </Card>
        <RouterPorts upnp={!!c?.router_ip} nat={c?.nat} ipv6={c?.public_ipv6} data={router.data ?? undefined} refresh={router.refresh} />
        <CustomPorts conn={c ?? undefined} onChange={router.refresh} />
        <ContainerIpv6 />
        <OutsideTest />
      </Grid>
      <Section>Cloudflare Tunnel</Section>
      <Card>
        <Text block style={{ marginBottom: 8 }}>Publish apps without opening ports — works behind CGNAT. In Cloudflare Zero Trust, create a tunnel, add public hostnames pointing to <b>http://techomato-traefik:80</b>, then paste the tunnel token here. Turn off <b>Automatic HTTPS</b> in those apps' settings: Cloudflare already serves HTTPS, and the app's own redirect would loop.</Text>
        <Row k="Status" v={<><StatusDot ok={tunnel.data?.status === 'running'} />{tunnel.data?.status ?? 'off'}</>} />
        <div style={{ display: 'flex', gap: 8, marginTop: 12 }}>
          <Input aria-label="Cloudflare tunnel token" type="password" value={token} onChange={(_, d) => setToken(d.value)} placeholder="Tunnel token" style={{ flexGrow: 1 }} />
          <Button appearance="primary" disabled={locked() || (!token)} onClick={async () => { await act('Tunnel connected', () => post('/api/tunnel', { token })); setToken(''); tunnel.refresh() }}>Connect</Button>
          {tunnel.data?.status && <Button disabled={locked()} onClick={async () => { if (!await confirmAsk('Disconnect the Cloudflare tunnel?', 'Sites published through it stop being reachable from the internet.', 'Disconnect')) return; await act('Tunnel removed', () => post('/api/tunnel', { token: '' })); tunnel.refresh() }}>Disconnect</Button>}
        </div>
      </Card>
    </>
  )
}

/** Every app domain with the record it needs, whether it points here, and automatic Cloudflare DNS. */
function DnsTab() {
  const conn = usePoll('/api/connectivity', 0)
  const c = conn.data
  return (
    <>
      <Card style={{ padding: 0 }}>
        <Table aria-label="Domains">
          <TableHeader><TableRow><TableHeaderCell style={{ width: '22%' }}>Domain</TableHeaderCell><TableHeaderCell style={{ width: '10%' }}>App</TableHeaderCell><TableHeaderCell style={{ width: '38%' }}>Record to add</TableHeaderCell><TableHeaderCell style={{ width: '18%' }}>DNS resolves to</TableHeaderCell><TableHeaderCell style={{ width: '12%' }}>Points here</TableHeaderCell></TableRow></TableHeader>
          <TableBody>
            {(c?.domains ?? []).map((d: any) => (
              <TableRow key={d.domain} className="dns-row">
                <TableCell>{d.domain}</TableCell><TableCell>{d.app}</TableCell>
                <TableCell style={{ fontFamily: tokens.fontFamilyMonospace }}>
                  {d.records.map((r: any) => <div key={r.type}>{recordText(d.domain, r)}</div>)}
                  {d.auto && <Badge appearance="outline" color="success">updated automatically</Badge>}
                </TableCell>
                <TableCell>{d.resolves_to.join(', ') || 'not found'}{d.proxied && <Text block size={200}>(Cloudflare proxy)</Text>}</TableCell>
                <TableCell>{d.points_here ? <Checkmark20Regular aria-label="Points here" color={tokens.colorPaletteGreenForeground1} />
                  : d.proxied ? <Text size={200}>Behind Cloudflare: turn on Automatic DNS below to check</Text>
                    : <Dismiss20Regular aria-label="Does not point here" color={tokens.colorPaletteRedForeground1} />}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {!c?.domains?.length && <Text block style={{ padding: 16 }}>Add domains in an app's settings. They appear here with the exact DNS record to create.</Text>}
      </Card>
      <CloudflareDns onChange={conn.refresh} />
      <Card>
        <Text weight="semibold" block style={{ marginBottom: 8 }}>How to add the DNS record</Text>
        <Text block>With Automatic DNS above, Techomato does this for you. Otherwise, at your DNS provider open the DNS settings of your domain and add the record shown above for each domain (Type · Name · Value · Cloudflare proxy). Name is the part before your main domain: <code>app</code> for app.example.com, <code>@</code> for example.com itself; www.example.com needs its own record.</Text>
        <ul style={{ margin: '8px 0', paddingLeft: 20, lineHeight: 1.6 }}>
          <li><b>IPv4 (A record → {c?.public_ip ?? 'your public IPv4'}):</b> needs a real public IP (not CGNAT) and TCP 80 and 443 forwarded on the router. In Cloudflare use <b>DNS only</b> (grey cloud).</li>
          <li><b>IPv6 (AAAA record → {c?.public_ipv6 ?? 'this server\'s IPv6'}):</b> works behind CGNAT (Jio, Airtel). In Cloudflare use <b>Proxied</b> (orange cloud) so IPv4-only visitors reach you too, set <b>SSL/TLS</b> to <b>Full</b>, and allow inbound TCP 80 and 443 to that address in the router's IPv6 firewall.</li>
        </ul>
        <Text block>Delete any other A, AAAA or CNAME record with the same name, or some visitors reach the old address. Changes usually show up within minutes; Points here turns green when it works.</Text>
        <Text block style={{ marginTop: 8, color: tokens.colorNeutralForeground2 }}>Using the Cloudflare Tunnel (Internet & HTTPS tab) instead? Add no A record: Cloudflare creates the DNS record when you add the public hostname to the tunnel, and no ports need forwarding.</Text>
      </Card>
    </>
  )
}

function Firewall() {
  const { data, error, loading, refresh } = usePoll('/api/firewall', 10000)
  const act = useAction()
  const [switching, setSwitching] = useState(false)
  const setFirewall = async (on: boolean) => {
    // off opens every port to the network (and, over IPv6, the internet): ask first
    if (!on && !await confirmAsk('Turn the firewall off?', 'Every port on this server becomes reachable from your network and, over IPv6, from the internet.', 'Disable')) return
    setSwitching(true)
    await act(on ? 'Firewall on' : 'Firewall off', () => post(`/api/firewall/${on ? 'enable' : 'disable'}`))
    setSwitching(false); refresh()
  }
  const [r, setR] = useState({ action: 'allow', port: '', proto: '', from: '', comment: '' })
  if (loading && !data) return <Loading />
  return (
    <>
      <ErrorBar error={error && `${error} — install ufw with "sudo techomato-setup".`} onRetry={refresh} />
      {data && <>
        <Card style={{ display: 'flex', alignItems: 'center', gap: 16, marginBottom: 8 }}>
          <div style={{ flexGrow: 1 }}>
            <Text weight="semibold" block>Firewall {data.active ? 'on' : 'off'}</Text>
            <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{data.defaults ?? 'Turning it on keeps SSH, HTTP/S, RDP and WireGuard open.'} Rules from Anywhere cover both IPv4 and IPv6.</Text>
          </div>
          <Switch aria-label="Firewall" checked={data.active} disabled={locked() || switching} onChange={(_, d) => setFirewall(d.checked)} />
        </Card>
        <MessageBar intent="info" style={{ marginBottom: 8 }}><MessageBarBody>Ports published by Docker containers bypass this firewall. Keep databases private or bound to localhost.</MessageBarBody></MessageBar>
        <Card style={{ display: 'flex', gap: 8, alignItems: 'end', flexWrap: 'wrap', marginBottom: 8 }}>
          <Field label="Action"><Dropdown value={r.action} selectedOptions={[r.action]} onOptionSelect={(_, d) => setR({ ...r, action: d.optionValue! })} style={{ minWidth: 120 }}>
            {['allow', 'deny', 'reject', 'limit'].map(a => <Option key={a} text={a}>{a}{a === 'limit' ? ' (brute-force protection)' : ''}</Option>)}
          </Dropdown></Field>
          <Field label="Port"><Input value={r.port} onChange={(_, d) => setR({ ...r, port: d.value })} placeholder="22 or 6000:6100" /></Field>
          <Field label="Protocol"><Dropdown value={r.proto || 'any'} selectedOptions={[r.proto]} onOptionSelect={(_, d) => setR({ ...r, proto: d.optionValue! })} style={{ minWidth: 100 }}>
            <Option value="">any</Option><Option value="tcp">tcp</Option><Option value="udp">udp</Option>
          </Dropdown></Field>
          <Field label="From"><Input value={r.from} onChange={(_, d) => setR({ ...r, from: d.value })} placeholder="anywhere or 10.0.0.0/8" /></Field>
          <Field label="Note"><Input value={r.comment} onChange={(_, d) => setR({ ...r, comment: d.value })} /></Field>
          <Button appearance="primary" icon={<Add20Regular />} disabled={locked() || (!r.port)} onClick={async () => { if (await act('Rule added', () => post('/api/firewall/rules', r))) setR({ ...r, port: '', from: '', comment: '' }); refresh() }}>Add rule</Button>
        </Card>
        <Card style={{ padding: 0 }}>
          <Table aria-label="Firewall rules">
            <TableHeader><TableRow><TableHeaderCell style={{ width: 60 }}>#</TableHeaderCell><TableHeaderCell>To</TableHeaderCell><TableHeaderCell>Action</TableHeaderCell><TableHeaderCell>From</TableHeaderCell><TableHeaderCell style={{ width: 60 }} /></TableRow></TableHeader>
            <TableBody>
              {data.rules.map((x: any) => (
                <TableRow key={x.number}>
                  <TableCell>{x.number}</TableCell><TableCell>{x.to}</TableCell><TableCell>{x.action}</TableCell><TableCell>{x.from}</TableCell>
                  <TableCell><Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label="Delete rule" onClick={async () => await confirmAsk(`Delete rule ${x.number} (${x.to} ${x.action})?`) && act('Rule deleted', () => api('DELETE', `/api/firewall/rules/${x.number}`)).then(refresh)} /></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {!data.rules.length && <Text block style={{ padding: 16 }}>No rules.</Text>}
        </Card>
      </>}
    </>
  )
}

function Vpn() {
  const { data, error, refresh } = usePoll('/api/vpn', 5000)
  const conn = usePoll('/api/connectivity', 0)
  const act = useAction()
  const [endpoint, setEndpoint] = useState('')
  const [device, setDevice] = useState('')
  const [adding, setAdding] = useState(false)
  const [config, setConfig] = useState<string | null>(null)
  if (!data) return error ? <ErrorBar error={error} onRetry={refresh} /> : <Loading />
  return (
    <>
      <Card style={{ marginBottom: 8 }}>
        <Text weight="semibold" block>WireGuard VPN {data.configured && (data.running ? <Badge color="success">running</Badge> : <Badge color="danger">stopped</Badge>)}</Text>
        <Hint style={{ margin: '4px 0 12px' }}>Reach this server — its apps, databases and remote desktop — securely from anywhere.
          Devices added from now on can use IPv4 and IPv6 inside the tunnel. Over IPv4, forward UDP {data.port || 51820} on your router (impossible behind CGNAT). Over IPv6, allow inbound UDP {data.port || 51820} to this server's IPv6 in the router's IPv6 firewall; the device must have IPv6 too (most mobile networks do).</Hint>
        {/* the buttons sit inside the field: beside it they would line up with its hint instead of the input */}
        <Field label="Public address of this server" hint="Devices connect to this address. Changing it only affects devices added afterwards.">
          {field => <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <Input {...field} style={{ flexGrow: 1, minWidth: 260 }} value={endpoint || data.endpoint} onChange={(_, d) => setEndpoint(d.value)} placeholder={(conn.data?.nat === 'cgnat' && conn.data?.public_ipv6) || conn.data?.public_ip || 'vpn.example.com'} />
            {conn.data?.public_ip && <Button onClick={() => setEndpoint(conn.data.public_ip)}>Use IPv4</Button>}
            {conn.data?.public_ipv6 && <Button onClick={() => setEndpoint(conn.data.public_ipv6)}>Use IPv6</Button>}
            <Button disabled={locked()} appearance="primary" onClick={async () => { await act(data.configured ? 'VPN updated' : 'VPN ready', () => post('/api/vpn', { endpoint: endpoint || data.endpoint || (conn.data?.nat === 'cgnat' && conn.data?.public_ipv6) || conn.data?.public_ip, port: 51820 })); refresh() }}>{data.configured ? 'Update' : 'Set up VPN'}</Button>
          </div>}
        </Field>
      </Card>
      {data.configured && <>
        <Card style={{ display: 'flex', gap: 8, alignItems: 'end', marginBottom: 8 }}>
          <Field label="Add a device" style={{ flexGrow: 1 }}><Input value={device} onChange={(_, d) => setDevice(d.value.toLowerCase())} placeholder="laptop" /></Field>
          <Button appearance="primary" icon={<Add20Regular />} disabled={locked() || (!device || adding)} onClick={async () => {
            setAdding(true)
            try { const r = await post('/api/vpn/peers', { name: device }); setConfig(r.config); setDevice(''); refresh() } catch (e) { act('Add device', () => Promise.reject(e)) } finally { setAdding(false) }
          }}>{adding ? 'Adding…' : 'Add'}</Button>
        </Card>
        <Card style={{ padding: 0 }}>
          <Table aria-label="VPN devices">
            <TableHeader><TableRow><TableHeaderCell>Device</TableHeaderCell><TableHeaderCell>VPN IP</TableHeaderCell><TableHeaderCell>Last handshake</TableHeaderCell><TableHeaderCell>Traffic</TableHeaderCell><TableHeaderCell style={{ width: 60 }} /></TableRow></TableHeader>
            <TableBody>
              {data.peers.map((p: any) => (
                <TableRow key={p.name}>
                  <TableCell><StatusDot ok={!!p.handshake && Date.now() / 1000 - p.handshake < 180} />{p.name}</TableCell>
                  <TableCell>{p.ip}</TableCell><TableCell>{p.handshake ? ago(p.handshake) : 'never'}</TableCell>
                  <TableCell>↓ {bytes(p.tx)} ↑ {bytes(p.rx)}</TableCell>
                  <TableCell><Button disabled={locked()} appearance="subtle" icon={<Delete20Regular />} aria-label="Remove device" onClick={async () => await confirmAsk(`Remove ${p.name}?`, 'It can no longer connect.', 'Remove') && act('Device removed', () => api('DELETE', `/api/vpn/peers/${p.name}`)).then(refresh)} /></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      </>}
      <Dialog open={!!config} onOpenChange={(_, d) => !d.open && setConfig(null)}>
        <DialogSurface style={{ maxWidth: 560 }}><DialogBody>
          <DialogTitle>Device configuration</DialogTitle>
          <DialogContent>
            <Text block style={{ marginBottom: 8 }}>Phone or tablet: in the WireGuard app tap + and scan this code. Computer: copy the text below and import it. Both contain the device's private key and are shown only once.</Text>
            {config && <QrCode text={config} label="QR code of this device's configuration" />}
            <Output height="auto">{config}</Output>
          </DialogContent>
          <DialogActions>
            <Button icon={<Copy20Regular />} onClick={() => config && act('Copied', () => navigator.clipboard.writeText(config))}>Copy</Button>
            <Button appearance="primary" onClick={() => setConfig(null)}>Done</Button>
          </DialogActions>
        </DialogBody></DialogSurface>
      </Dialog>
    </>
  )
}

function RemoteDesktop() {
  const { data, refresh } = usePoll('/api/remote-desktop', 10000)
  const act = useAction()
  const [u, setU] = useState('')
  const [p, setP] = useState('')
  if (!data) return <Loading />
  return (
    <>
      {!data.available && <ErrorBar error={`GNOME Remote Desktop is not available: ${data.error}`} />}
      <Card style={{ marginBottom: 8 }}>
        <Text weight="semibold" block>Remote desktop (RDP)</Text>
        <Hint style={{ margin: '4px 0 12px' }}>
          Control this server's Ubuntu desktop from Windows Remote Desktop, Remmina or any RDP app — with keyboard, mouse, clipboard and audio. For access outside your network, connect through the VPN first.
        </Hint>
        <Row k="Status" v={<><StatusDot ok={!!data.rdp_enabled && data.service_active} />{data.rdp_enabled ? (data.service_active ? 'enabled' : 'enabled, service stopped') : 'disabled'}</>} />
        <Row k="Port" v={data.port ?? '3389'} />
        <Row k="Username" v={data.username} />
      </Card>
      <Ipv6Address />
      <Card style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 12, alignItems: 'start' }}>
        <Field label="RDP username"><Input value={u} onChange={(_, d) => setU(d.value)} /></Field>
        <Field label="RDP password" hint="At least 8 characters"><Input type="password" value={p} onChange={(_, d) => setP(d.value)} /></Field>
        <div style={{ gridColumn: '1 / -1', display: 'flex', gap: 8 }}>
        <Button appearance="primary" disabled={locked() || (!u || p.length < 8)} onClick={async () => { if (await act('Remote desktop enabled', () => post('/api/remote-desktop/enable', { username: u, password: p }))) setP(''); refresh() }}>{data.rdp_enabled ? 'Update credentials' : 'Enable'}</Button>
        {data.rdp_enabled && <Button disabled={locked()} onClick={async () => { await act('Remote desktop disabled', () => post('/api/remote-desktop/disable')); refresh() }}>Disable</Button>}
        </div>
      </Card>
    </>
  )
}

export default function Network() {
  // a tab saved by an older version (lb, domains) falls back to the first one
  const [tab, setTab] = useState(() => { try { const t = location.hash.slice(1).split('/')[1] || (localStorage.getItem('net-tab') ?? ''); return ['internet', 'dns', 'firewall', 'vpn', 'remote'].includes(t) ? t : 'internet' } catch { return 'internet' } })
  const pick = (t: string) => { setTab(t); try { localStorage.setItem('net-tab', t) } catch { /* ignore */ } }
  return (
    <Page title="Network">
      <TabList selectedValue={tab} onTabSelect={(_, d) => pick(d.value as string)} style={{ marginBottom: 16 }}>
        <Tab value="internet">Internet & HTTPS</Tab><Tab value="dns">Domains & DNS</Tab><Tab value="firewall">Firewall</Tab><Tab value="vpn">VPN</Tab><Tab value="remote">Remote desktop</Tab>
      </TabList>
      {tab === 'internet' && <Internet />}
      {tab === 'dns' && <DnsTab />}
      {tab === 'firewall' && <Firewall />}
      {tab === 'vpn' && <Vpn />}
      {tab === 'remote' && <RemoteDesktop />}
    </Page>
  )
}
