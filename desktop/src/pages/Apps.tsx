import {
  Accordion, AccordionHeader, AccordionItem, AccordionPanel, Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input, Option,
  Radio, RadioGroup, Switch, Tab, TabList, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea, tokens, MessageBarBody, MessageBar,
} from '@fluentui/react-components'
import {
  Add20Regular, ArrowClockwise20Regular, ArrowUndo20Regular, Delete20Regular, Edit20Regular, Globe20Regular,
  Copy20Regular, Play20Regular, Rocket20Regular, Rocket24Regular, RecordStop20Regular,
} from '@fluentui/react-icons'
import { useEffect, useState } from 'react'
import { bytes, get, post, usePoll } from '../api'
import DnsChoice, { VpnSwitches, recordText, type DnsInfo } from './DnsChoice'
import { Card, Empty, Tile, ErrorBar, Grid, Loading, Output, Page, Row, Section, StatusDot, ago, clickable, useSubPage, confirmAsk, promptAsk, useAction, Hint, Recipients, locked } from '../ui'

type Deploy = { id: string; ts: number; commit: string | null; image: string; status: string; reason: string }
type App = {
  name: string; environment: string; source: string; repo: string; branch: string; root_dir: string; image: string; port: number
  domains: string[]; https: boolean; vpn_only?: boolean; vpn_https?: boolean; dns_off?: boolean; dns: string; env: Record<string, string>; build_env?: Record<string, string>; replicas: number; cpus: string; memory: string; health_path: string
  auto_deploy: boolean; stopped: boolean; deploys: Deploy[]; created: number
  email_alerts?: boolean; alert_to?: string
  path: string; workers: Worker[]; cron: Cron[]; deploy_token: string; preview_of: string
  runtime: string; runtime_version: string; install_cmd: string; build_cmd: string; start_cmd: string; output_dir: string; dockerfile: string
}
type Runtime = { id: string; name: string; description: string; versions: string[]; port: number; fields: string[]; install: string; build: string; start: string; output: string; note: string }
type Worker = { name: string; command: string; replicas: number }
type Cron = { name: string; command: string; every_minutes: number; last_run?: number; last_ok?: boolean | null }
// "name = command" and "name | minutes | command", one per line
const workersText = (w: Worker[]) => w.map(x => `${x.name} = ${x.command}`).join('\n')
const parseWorkers = (t: string): Worker[] => t.split('\n').filter(l => l.includes('=')).map(l => ({ name: l.slice(0, l.indexOf('=')).trim(), command: l.slice(l.indexOf('=') + 1).trim(), replicas: 1 }))
const cronText = (c: Cron[]) => c.map(x => `${x.name} | ${x.every_minutes} | ${x.command}`).join('\n')
const parseCron = (t: string, old: Cron[]): Cron[] => t.split('\n').map(l => l.split('|')).filter(p => p.length >= 3)
  .map(([n, m, ...c]) => ({ ...old.find(o => o.name === n.trim()), name: n.trim(), every_minutes: +m.trim() || 60, command: c.join('|').trim() }))
const blank: App = {
  name: '', environment: 'production', source: 'git', repo: '', branch: 'main', root_dir: '', image: '', domains: [], https: true, vpn_only: false, vpn_https: false, dns_off: false, dns: '',
  env: {}, replicas: 1, cpus: '', memory: '', health_path: '', auto_deploy: true, stopped: false, deploys: [], created: 0,
  path: '', workers: [], cron: [], deploy_token: '', preview_of: '',
  runtime: 'auto', runtime_version: '', install_cmd: '', build_cmd: '', start_cmd: '', output_dir: '', dockerfile: '', port: 8080,
}
const STATUS: Record<string, 'success' | 'danger' | 'warning' | 'informative'> = { live: 'success', failed: 'danger', building: 'warning', superseded: 'informative' }
const secured = (a: App) => a.vpn_only ? !!a.vpn_https : a.https
const url = (a: App) => a.domains[0] ? `${secured(a) ? 'https' : 'http'}://${a.domains[0]}` : `http://${a.name}.localhost`

type Instance = { id: string; name: string; state: string; status: string; image: string; cpu: number | null; memory: number | null; network: number | null }
type Overview = {
  instances: Instance[]; dns_auto: boolean
  domains: { domain: string; resolves_to: string[]; points_here: boolean; proxied: boolean }[]
  deploys: { total: number; failed: number; last: Deploy | null; live: Deploy | null }
}


/** The setup a VPN-only app needs, shown under its checkbox. */
function VpnOnlyHelp({ domains, https, manual }: { domains: string[]; https: boolean; manual: boolean }) {
  const vpn = usePoll<{ configured: boolean }>('/api/vpn', 0).data
  const dns = usePoll<DnsInfo>('/api/dns', 0).data
  return (
    <MessageBar intent={!domains.length || vpn?.configured === false ? 'warning' : 'info'}>
      <MessageBarBody>
        <Text block weight="semibold">Setup</Text>
        <ol style={{ margin: '6px 0', paddingLeft: 20 }}>
          <li>{vpn?.configured ? 'The VPN is set up.' : <><b>Set up the VPN first</b> under Network → VPN.</>} Add each phone or laptop there and switch its tunnel on.</li>
          <li>{domains.length ? 'DNS record for each domain (Type · Name · Value · Cloudflare proxy):' : <><b>Enter a custom domain above</b>, for example app.example.com.</>}
            {domains.map(d => <Text key={d} block font="monospace" size={200}>{d}: {recordText(d, { type: 'A', value: '10.88.0.1', proxied: false })}</Text>)}
            {dns?.configured && !manual
              ? 'Techomato creates it in Cloudflare when you save. If a record for this name points somewhere else, delete it there.'
              : 'Add it at your DNS provider and delete any other A or AAAA record for the name.'}</li>
          <li>Save, then with the VPN on open <b>{https ? 'https://' : 'http://'}</b>{!https && ' (not https)'} and the domain.</li>
          <li>Check from a device with the VPN off: the app must not open.</li>
        </ol>
        {https ? 'The first certificate takes a minute or two.' : 'The app is served over HTTP; the VPN encrypts the traffic. For features that browsers allow only on HTTPS, turn on HTTPS over the VPN.'} See Help → Apps.
      </MessageBarBody>
    </MessageBar>
  )
}

/** Live view of one app: instances with CPU / memory / network, domains and how they resolve, deploy record. */
function AppOverview({ app: a }: { app: App }) {
  const { data, error } = usePoll<Overview>(`/api/apps/${a.name}/overview`, 5000)
  const traffic = usePoll<{ ts: number; rps: number; errors: number }[]>(`/api/apps/${a.name}/traffic`, 10000).data ?? []
  if (!data) return error ? <ErrorBar error={error} /> : <Loading />
  const now = traffic[traffic.length - 1]
  const rate = (v?: number) => `${(v ?? 0) < 10 ? (v ?? 0).toFixed(2) : (v ?? 0).toFixed(0)}/s`
  // each point is the rate since the point before it (10 s for the first); gaps while Traefik was down are longer
  const secs = traffic.map((t, i) => i ? t.ts - traffic[i - 1].ts : 10)
  const peak = Math.max(0, ...traffic.map(t => t.rps))
  const span = traffic.length ? `last ${Math.max(1, Math.round(secs.reduce((s, x) => s + x, 0) / 60))} min` : 'measuring: the graph starts in about 20 seconds'
  const up = data.instances.filter(i => i.state === 'running')
  const cpu = up.reduce((s, i) => s + (i.cpu ?? 0), 0)
  const mem = up.reduce((s, i) => s + (i.memory ?? 0), 0)
  const net = up.reduce((s, i) => s + (i.network ?? 0), 0)
  const d = data.deploys
  return (
    <>
      <Grid min={180}>
        <Tile label="Status" value={<><StatusDot ok={!a.stopped && up.length > 0} bad={!a.stopped && !up.length} />{a.stopped ? 'Stopped' : up.length ? 'Running' : 'Down'}</>}
          sub={`${up.length} of ${data.instances.length} containers running`} />
        <Tile label="CPU" value={`${cpu.toFixed(1)}%`} sub={a.cpus ? `limit ${a.cpus} CPU` : '100% = one CPU core'} />
        <Tile label="Memory" value={bytes(mem)} sub={a.memory ? `limit ${a.memory}` : 'no limit'} />
        <Tile label="Network" value={bytes(net)} sub="received + sent since start" />
        <Tile label="Requests" value={rate(now?.rps)} sub={traffic.length ? `peak ${rate(peak)} · ${span}` : span}
          series={traffic.map(t => t.rps)} max={Math.max(0.01, peak)} color={tokens.colorPaletteTealBorderActive} />
        <Tile label="Server errors (5xx)" value={rate(now?.errors)} sub={traffic.length ? `${traffic.reduce((s, t, i) => s + t.errors * secs[i], 0).toFixed(0)} in the ${span}` : span}
          series={traffic.map(t => t.errors)} max={Math.max(0.01, ...traffic.map(t => t.errors))} color={tokens.colorPaletteRedBorderActive} />
        <Tile label="Live version" value={d.live?.commit ?? d.live?.id ?? 'none'} sub={d.live ? `deployed ${ago(d.live.ts)}` : 'not deployed yet'} />
        <Tile label="Deploys" value={d.total} sub={d.last ? <>{d.failed} failed · last <Badge size="small" appearance="tint" color={STATUS[d.last.status] ?? 'informative'}>{d.last.status}</Badge> {ago(d.last.ts)}</> : 'none yet'} />
      </Grid>
      <Section>Containers</Section>
      <Card style={{ padding: 0 }}>
        <Table size="small" aria-label="Containers">
          <TableHeader><TableRow>
            <TableHeaderCell>Name</TableHeaderCell><TableHeaderCell>State</TableHeaderCell><TableHeaderCell>CPU</TableHeaderCell>
            <TableHeaderCell>Memory</TableHeaderCell><TableHeaderCell>Network</TableHeaderCell><TableHeaderCell>Image</TableHeaderCell>
          </TableRow></TableHeader>
          <TableBody>{data.instances.map(i => (
            <TableRow key={i.id}>
              <TableCell><Text font="monospace" size={200}>{i.name}</Text></TableCell>
              <TableCell><StatusDot ok={i.state === 'running'} bad={i.state !== 'running'} />{i.status}</TableCell>
              <TableCell>{i.cpu != null && i.state === 'running' ? `${i.cpu.toFixed(1)}%` : '—'}</TableCell>
              <TableCell>{i.memory != null && i.state === 'running' ? bytes(i.memory) : '—'}</TableCell>
              <TableCell>{i.network != null && i.state === 'running' ? bytes(i.network) : '—'}</TableCell>
              <TableCell><Text font="monospace" size={200}>{i.image}</Text></TableCell>
            </TableRow>
          ))}</TableBody>
        </Table>
        {!data.instances.length && <Text block style={{ padding: 16 }}>No containers. Deploy, or Start the app.</Text>}
      </Card>
      <Section>Domains</Section>
      <Card style={{ padding: 0 }}>
        <Table size="small" aria-label="Domains">
          <TableHeader><TableRow><TableHeaderCell>Domain</TableHeaderCell><TableHeaderCell>DNS resolves to</TableHeaderCell><TableHeaderCell>Points here</TableHeaderCell></TableRow></TableHeader>
          <TableBody>
            {!data.domains.length && <TableRow><TableCell><Text font="monospace" size={200}>http://{a.name}.localhost</Text></TableCell><TableCell>this server only (add a custom domain in Settings)</TableCell><TableCell>—</TableCell></TableRow>}
            {data.domains.map(x => (
              <TableRow key={x.domain}>
                <TableCell><Text font="monospace" size={200}>{secured(a) ? 'https' : 'http'}://{x.domain}</Text></TableCell>
                <TableCell>{x.resolves_to.join(', ') || 'not found'}{x.proxied && ' (Cloudflare proxy)'}</TableCell>
                <TableCell>{x.points_here ? <Badge color="success">yes</Badge> : x.proxied && !data.dns_auto ? <Badge color="informative">behind Cloudflare</Badge> : <Badge color="danger">no</Badge>}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        <Hint style={{ padding: '8px 12px' }}>
          {a.vpn_only ? `VPN only: each domain needs an A record to 10.88.0.1, DNS only${data.dns_auto && !a.dns_off ? ', which Techomato keeps for you' : ''}.` : a.dns ? `DNS record: ${a.dns === 'a' ? 'IPv4 (A)' : a.dns === 'aaaa' ? 'IPv6 (AAAA, proxied)' : 'A and AAAA'}${data.dns_auto ? ', updated automatically' : ''}.` : 'DNS is managed by hand.'} Network → Domains & DNS shows the exact records.
        </Hint>
      </Card>
    </>
  )
}

function AppForm({ initial, onClose }: { initial: App | null; onClose: (saved: boolean) => void }) {
  const editing = !!initial?.created
  // older apps have no type: an image app is "image", anything else was auto-detected
  const [f, setF] = useState<App>(() => initial ? { ...initial, runtime: initial.runtime || (initial.source === 'image' ? 'image' : 'auto') } : blank)
  const [runtimes, setRuntimes] = useState<Runtime[]>([])
  // Auto-detect first: the safe choice when you are not sure, so it is also the default
  useEffect(() => { get<Runtime[]>('/api/runtimes').then(r => setRuntimes([...r.filter(x => x.id === 'auto'), ...r.filter(x => x.id !== 'auto')])).catch(() => {}) }, [])
  const rt = runtimes.find(r => r.id === f.runtime)
  const has = (field: string) => !!rt?.fields.includes(field)
  const pickType = (r: Runtime) => setF({
    ...f, runtime: r.id, runtime_version: '',
    source: r.id === 'image' ? 'image' : f.source === 'image' ? 'git' : f.source,
    port: editing ? f.port : r.port,
  })
  const [env, setEnv] = useState(() => Object.entries(initial?.env ?? {}).map(([k, v]) => `${k}=${v}`).join('\n'))
  const [buildEnv, setBuildEnv] = useState(() => Object.entries(initial?.build_env ?? {}).map(([k, v]) => `${k}=${v}`).join('\n'))
  const [busy, setBusy] = useState(false)
  const [workers, setWorkers] = useState(() => workersText(initial?.workers ?? []))
  const [cron, setCron] = useState(() => cronText(initial?.cron ?? []))
  const act = useAction()
  // the form shows what a first deploy needs; the rest sits in sections that open on demand
  const [openSections, setOpenSections] = useState<string[]>([])
  const lines = (t: string) => t.split('\n').filter(l => l.trim() && !l.trim().startsWith('#')).length
  const needStart = rt?.id === 'python' && !f.start_cmd
  const missing = !f.name ? 'Enter a name'
    : f.source === 'git' && !f.repo ? 'Enter the repository URL'
    : (f.source === 'archive' || f.source === 'folder') && !f.path ? `Enter the ${f.source === 'archive' ? 'archive' : 'folder'}`
    : f.source === 'image' && !f.image ? 'Enter the image'
    : needStart ? 'Enter a start command under Build and run' : ''
  const set = <K extends keyof App>(k: K, v: App[K]) => setF({ ...f, [k]: v })
  const submit = async () => {
    const parseEnv = (text: string) => Object.fromEntries(text.split('\n').map(l => l.trim()).filter(l => l && !l.startsWith('#') && l.includes('='))
      .map(l => [l.slice(0, l.indexOf('=')).trim(), l.slice(l.indexOf('=') + 1)]))
    setBusy(true)
    const ok = await act(editing ? `Saved ${f.name} — redeploy to apply` : `Deploying ${f.name}`, async () => {
      await post('/api/apps', { ...f, env: parseEnv(env), build_env: parseEnv(buildEnv), workers: parseWorkers(workers), cron: parseCron(cron, f.cron ?? []) })
      // an older Core drops the setting silently, which would leave the app open to everyone
      if (f.vpn_only && !(await get<App>(`/api/apps/${f.name}`)).vpn_only) throw new Error('This server runs an older Techomato Core without VPN only: the app is NOT protected. Update Core, then save again.')
    })
    setBusy(false)
    if (ok) onClose(true)
  }
  return (
    <Dialog open onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 680 }}>
        <DialogBody>
          <DialogTitle>{editing ? `Settings · ${f.name}` : 'New app'}</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12, maxHeight: '70vh', overflowY: 'auto', paddingRight: 8 }}>
            <div style={{ display: 'grid', gridTemplateColumns: '2fr 1fr', gap: 12 }}>
              <Field label="Name" required hint="Lowercase, digits and dashes"><Input disabled={editing} value={f.name} onChange={(_, d) => set('name', d.value.toLowerCase())} /></Field>
              <Field label="Environment">
                <Dropdown value={f.environment} selectedOptions={[f.environment]} onOptionSelect={(_, d) => set('environment', d.optionValue!)}>
                  {['production', 'staging', 'preview', 'development'].map(e => <Option key={e}>{e}</Option>)}
                </Dropdown>
              </Field>
            </div>
            <Field label="App type">
              <div role="radiogroup" aria-label="App type" style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(140px, 1fr))', gap: 8 }}
                onKeyDown={e => {
                  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
                  if (!step) return
                  e.preventDefault()
                  const i = (runtimes.findIndex(r => r.id === f.runtime) + step + runtimes.length) % runtimes.length
                  pickType(runtimes[i]);
                  (e.currentTarget.querySelectorAll('[role=radio]')[i] as HTMLElement | undefined)?.focus()
                }}>
                {runtimes.map((r, i) => (
                  <Button key={r.id} role="radio" aria-checked={f.runtime === r.id} appearance={f.runtime === r.id ? 'primary' : 'secondary'}
                    tabIndex={f.runtime === r.id || (!rt && i === 0) ? 0 : -1}
                    onClick={() => pickType(r)} style={{ flexDirection: 'column', alignItems: 'flex-start', justifyContent: 'flex-start', height: 'auto', padding: '8px 10px', textAlign: 'left' }}>
                    <span style={{ fontWeight: 600 }}>{r.name}</span>
                    <span style={{ fontSize: 12, fontWeight: 400, opacity: 0.85 }}>{r.description}</span>
                  </Button>
                ))}
              </div>
            </Field>
            {f.source !== 'image' && <Field label="Source">
              <RadioGroup layout="horizontal" value={f.source} onChange={(_, d) => set('source', d.value)}>
                <Radio value="git" label="Git repository" /><Radio value="archive" label="ZIP / tarball" /><Radio value="folder" label="Folder" />
              </RadioGroup>
            </Field>}
            {f.source === 'git' ? <>
              <Field label="Repository URL" required hint="GitHub, GitLab, Bitbucket or a local path. Private: https://<token>@github.com/you/app.git">
                <Input value={f.repo} onChange={(_, d) => set('repo', d.value)} placeholder="https://github.com/you/app.git" />
              </Field>
              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
                <Field label="Branch"><Input value={f.branch} onChange={(_, d) => set('branch', d.value)} /></Field>
                <Field label="Root directory" hint="For monorepos"><Input value={f.root_dir} onChange={(_, d) => set('root_dir', d.value)} placeholder="apps/web" /></Field>
              </div>
              <Switch checked={f.auto_deploy} onChange={(_, d) => set('auto_deploy', d.checked)} label="Deploy automatically when the branch gets new commits" />
            </> : f.source === 'archive' || f.source === 'folder' ? <>
              <Field label={f.source === 'archive' ? 'Archive' : 'Folder on this server'} required
                hint={f.source === 'archive' ? 'A .zip or .tar.gz under /srv, not /srv/apps (put it there with Files), or an https:// link' : 'A folder under /srv, not /srv/apps; its contents are copied and built on every deploy'}>
                <Input value={f.path} onChange={(_, d) => set('path', d.value)} placeholder={f.source === 'archive' ? '/srv/uploads/site.zip' : '/srv/projects/site'} />
              </Field>
              <Field label="Root directory" hint="Optional sub-folder to build"><Input value={f.root_dir} onChange={(_, d) => set('root_dir', d.value)} /></Field>
            </> : (
              <Field label="Image" required><Input value={f.image} onChange={(_, d) => set('image', d.value)} placeholder="ghcr.io/you/app:latest" /></Field>
            )}
            <Field label="Port" hint="The port your app listens on" style={{ maxWidth: 200 }}><Input type="number" value={String(f.port)} onChange={(_, d) => set('port', +d.value)} /></Field>
            <Field label="Custom domains" hint={`One per line. Leave empty to use http://${f.name || 'app'}.localhost on this server.`}>
              <Textarea value={f.domains.join('\n')} onChange={(_, d) => set('domains', d.value.split('\n').map(x => x.trim().toLowerCase()))} placeholder="app.example.com" />
            </Field>
            <Switch checked={!!f.vpn_only} onChange={(_, d) => set('vpn_only', d.checked)} label="VPN only: open this app only from devices connected to this server's VPN" />
            {initial?.vpn_only && !f.vpn_only && f.domains.some(Boolean) && <MessageBar intent="warning"><MessageBarBody>The DNS record still points to 10.88.0.1. Choose a record below, or change it yourself at your DNS provider.</MessageBarBody></MessageBar>}
            {f.vpn_only ? <>
              <VpnSwitches https={!!f.vpn_https} onHttps={v => set('vpn_https', v)} manual={!!f.dns_off} onManual={v => set('dns_off', v)} />
              <VpnOnlyHelp domains={f.domains.filter(Boolean)} https={!!f.vpn_https} manual={!!f.dns_off} />
            </> : <>
              {f.domains.some(Boolean) && <DnsChoice domains={f.domains.filter(Boolean)} value={f.dns ?? ''} onChange={v => set('dns', v)} />}
              <Switch checked={f.https} onChange={(_, d) => set('https', d.checked)} label="Automatic HTTPS (Let's Encrypt) and redirect HTTP to HTTPS" />
            </>}
            <Accordion multiple collapsible openItems={needStart ? [...openSections, 'build'] : openSections} onToggle={(_, d) => setOpenSections(d.openItems as string[])}>
              {rt && f.source !== 'image' && <AccordionItem value="build">
                <AccordionHeader>Build and run<Text size={200} style={{ color: tokens.colorNeutralForeground3, marginLeft: 8 }}>{[f.install_cmd || f.build_cmd || f.start_cmd ? 'Your own commands' : 'Default commands', f.runtime_version && `version ${f.runtime_version}`].filter(Boolean).join(' · ')}</Text></AccordionHeader>
                <AccordionPanel style={{ display: 'grid', gap: 12, paddingBottom: 12 }}>
                    {(rt.versions.length > 0 || has('dockerfile') || has('output') || has('docroot')) && <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
                      {rt.versions.length > 0 && <Field label={rt.id === 'static' ? 'Node.js version (build)' : `${rt.name} version`}>
                        <Dropdown value={f.runtime_version || rt.versions[0]} selectedOptions={[f.runtime_version || rt.versions[0]]} onOptionSelect={(_, d) => set('runtime_version', d.optionValue!)}>
                          {rt.versions.map(v => <Option key={v}>{v}</Option>)}
                        </Dropdown>
                      </Field>}
                      {has('output') && <Field label="Output folder" hint="What the build produces"><Input value={f.output_dir} onChange={(_, d) => set('output_dir', d.value)} placeholder={rt.output} /></Field>}
                      {has('docroot') && <Field label="Web root" hint="Folder served as the site, empty = project root"><Input value={f.output_dir} onChange={(_, d) => set('output_dir', d.value)} placeholder="public" /></Field>}
                      {has('dockerfile') && <Field label="Dockerfile" hint="Path inside the project"><Input value={f.dockerfile} onChange={(_, d) => set('dockerfile', d.value)} placeholder="Dockerfile" /></Field>}
                    </div>}
                    {has('install') && <Field label="Install command" hint="Empty = the default shown"><Input value={f.install_cmd} onChange={(_, d) => set('install_cmd', d.value)} placeholder={rt.install} style={{ fontFamily: tokens.fontFamilyMonospace }} /></Field>}
                    {has('build') && <Field label="Build command" hint="Empty = the default shown"><Input value={f.build_cmd} onChange={(_, d) => set('build_cmd', d.value)} placeholder={rt.build || 'none'} style={{ fontFamily: tokens.fontFamilyMonospace }} /></Field>}
                    {has('start') && <Field label="Start command" required={rt.id === 'python'} hint={rt.start ? 'Empty = the default shown' : 'Listen on 0.0.0.0 and the PORT variable'}>
                      <Input value={f.start_cmd} onChange={(_, d) => set('start_cmd', d.value)} placeholder={rt.start || 'gunicorn app:app --bind 0.0.0.0:$PORT'} style={{ fontFamily: tokens.fontFamilyMonospace }} />
                    </Field>}
                    {rt.note && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{rt.note}</Text>}
                </AccordionPanel>
              </AccordionItem>}
              <AccordionItem value="resources">
                <AccordionHeader>Resources, health and alerts<Text size={200} style={{ color: tokens.colorNeutralForeground3, marginLeft: 8 }}>{[`${f.replicas} instance${f.replicas === 1 ? '' : 's'}`, f.cpus || f.memory ? `limits ${[f.cpus && `${f.cpus} CPU`, f.memory].filter(Boolean).join(', ')}` : 'no limits', f.health_path && `health ${f.health_path}`, f.email_alerts && 'email on failure'].filter(Boolean).join(' · ')}</Text></AccordionHeader>
                <AccordionPanel style={{ display: 'grid', gap: 12, paddingBottom: 12 }}>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 12 }}>
                    <Field label="Instances"><Input type="number" min={1} max={20} value={String(f.replicas)} onChange={(_, d) => set('replicas', +d.value)} /></Field>
                    <Field label="CPU limit"><Input value={f.cpus} onChange={(_, d) => set('cpus', d.value)} placeholder="1.0" /></Field>
                    <Field label="Memory limit"><Input value={f.memory} onChange={(_, d) => set('memory', d.value)} placeholder="512m" /></Field>
                  </div>
                  <Field label="Health check path" hint="Unhealthy instances stop receiving traffic"><Input value={f.health_path} onChange={(_, d) => set('health_path', d.value)} placeholder="/health" /></Field>
                  <Switch checked={!!f.email_alerts} onChange={(_, d) => set('email_alerts', d.checked)} label="Email me when a deploy fails (set up in System → Email alerts)" />
                  {f.email_alerts && <Recipients value={f.alert_to ?? ''} onChange={v => setF(x => ({ ...x, alert_to: v }))} />}
                </AccordionPanel>
              </AccordionItem>
              <AccordionItem value="vars">
                <AccordionHeader>Variables, workers and cron<Text size={200} style={{ color: tokens.colorNeutralForeground3, marginLeft: 8 }}>{[`${lines(env)} variable${lines(env) === 1 ? '' : 's'}`, lines(workers) && `${lines(workers)} worker${lines(workers) === 1 ? '' : 's'}`, lines(cron) && `${lines(cron)} cron job${lines(cron) === 1 ? '' : 's'}`].filter(Boolean).join(' · ')}</Text></AccordionHeader>
                <AccordionPanel style={{ display: 'grid', gap: 12, paddingBottom: 12 }}>
                  <Field label="Environment variables and secrets" hint="KEY=value, one per line. Stored only on this server.">
                    <Textarea value={env} onChange={(_, d) => setEnv(d.value)} rows={5} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} placeholder={'DATABASE_URL=postgresql://…\nNODE_ENV=production'} />
                  </Field>
                  {f.runtime !== 'image' && <Field label="Build variables" hint="KEY=value, one per line. Used only while building. Their values can be read in the built website or image, so put no secrets here. Your own Dockerfile must declare each one with ARG.">
                    <Textarea value={buildEnv} onChange={(_, d) => setBuildEnv(d.value)} rows={2} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} placeholder="VITE_API_URL=https://api.example.com" />
                  </Field>}
                  <Field label="Background workers" hint="name = command, one per line. Run from the same build with the same variables.">
                    <Textarea value={workers} onChange={(_, d) => setWorkers(d.value)} rows={2} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} placeholder="queue = node worker.js" />
                  </Field>
                  <Field label="Cron jobs" hint="name | every N minutes | command, one per line. Each run uses a fresh container.">
                    <Textarea value={cron} onChange={(_, d) => setCron(d.value)} rows={2} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} placeholder="cleanup | 1440 | python manage.py clearsessions" />
                  </Field>
                </AccordionPanel>
              </AccordionItem>
            </Accordion>
          </DialogContent>
          <DialogActions fluid>
            {missing && <Text size={200} style={{ color: tokens.colorNeutralForeground3, marginRight: 'auto', alignSelf: 'center' }}>{missing} to continue.</Text>}
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || !!missing || busy} onClick={submit}>{editing ? 'Save' : 'Create and deploy'}</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function AppDetail({ name, onBack }: { name: string; onBack: () => void }) {
  const { data: a, error, refresh } = usePoll<App>(`/api/apps/${name}`, 3000)
  const act = useAction()
  const [tab, setTab] = useState('overview')
  const [edit, setEdit] = useState<App | null>(null)
  const deploys = [...(a?.deploys ?? [])].reverse()
  const [selected, setSelected] = useState<string>()
  const shown = selected ?? deploys[0]?.id
  const building = deploys.some(d => d.status === 'building')
  const log = usePoll<string>(tab === 'deploys' && shown ? `/api/apps/${name}/logs?deploy=${shown}` : null, building ? 2000 : 0)
  const runtime = usePoll<string>(tab === 'logs' ? `/api/apps/${name}/logs` : null, 4000)
  const errors = usePoll<{ count: number; message: string; last: string }[]>(tab === 'errors' ? `/api/apps/${name}/errors` : null, 15000)
  const [cronLog, setCronLog] = useState<{ job: string; text: string } | null>(null)
  const preview = async () => {
    const branch = await promptAsk('Branch to preview', '', 'Create preview')
    if (branch) await act('Preview deploying — find it in the app list', () => post(`/api/apps/${name}/preview`, { branch }))
  }
  const run = async (action: string, label: string) => { await act(label, () => post(`/api/apps/${name}/${action}`)); refresh() }

  if (!a) return <Page title={name} back={{ label: 'All apps', onClick: onBack }}><ErrorBar error={error} /><Loading /></Page>
  return (
    <Page title={a.name} back={{ label: 'All apps', onClick: onBack }} actions={<>
      <Button disabled={locked()} icon={<Edit20Regular />} onClick={() => setEdit(a)}>Settings</Button>
      {a.source === 'git' && !a.preview_of && <Button disabled={locked()} onClick={preview}>Preview branch</Button>}
      <Button disabled={locked()} icon={<ArrowClockwise20Regular />} onClick={async () => await confirmAsk(`Restart ${a.name}?`, 'Visitors may see errors for a few seconds while it starts again.', 'Restart') && run('restart', 'Restarted')}>Restart</Button>
      {a.stopped
        ? <Button disabled={locked()} icon={<Play20Regular />} onClick={() => run('start', 'Started')}>Start</Button>
        : <Button disabled={locked()} icon={<RecordStop20Regular />} onClick={async () => await confirmAsk(`Stop ${a.name}?`, 'Visitors get an error until you start it again.', 'Stop') && run('stop', 'Stopped')}>Stop</Button>}
      <Button appearance="primary" icon={<Rocket20Regular />} disabled={locked() || (building)} onClick={async () => { setSelected(undefined); await run('deploy', 'Deploy started') }}>Deploy</Button>
    </>}>
      <Grid min={300}>
        <Card>
          <Row k="URL" v={url(a)} mono />
          <Row k="Type" v={a.runtime ? `${a.runtime}${a.runtime_version ? ' ' + a.runtime_version : ''}` : a.source === 'image' ? 'image' : 'auto-detect'} />
          <Row k="Source" v={a.source === 'git' ? `${a.repo.replace(/\/\/[^@/]*@/, '//')} · ${a.branch}` : a.image} />
          <Row k="Environment" v={a.environment} />
          <Row k="Instances" v={`${a.replicas}${a.cpus ? ` · ${a.cpus} CPU` : ''}${a.memory ? ` · ${a.memory}` : ''}`} />
        </Card>
        <Card>
          <Row k="Domains" v={a.domains.join(', ') || 'none'} />
          <Row k="Access" v={a.vpn_only ? 'VPN only' : 'everyone'} />
          <Row k="HTTPS" v={secured(a) && a.domains.length ? "Let's Encrypt" : 'off'} />
          <Row k="Auto deploy" v={a.source === 'git' ? (a.auto_deploy ? 'on push' : 'off') : '—'} />
          <Row k="Variables" v={Object.keys(a.env).length} />
          {!!a.workers?.length && <Row k="Workers" v={a.workers.map(w => w.name).join(', ')} />}
          {a.preview_of && <Row k="Preview of" v={a.preview_of} />}
        </Card>
        {a.deploy_token && <Card>
          <Text weight="semibold" block style={{ marginBottom: 4 }}>Deploy webhook</Text>
          <Hint style={{ marginBottom: 4 }}>POST to this path from CI or a Git host to deploy. Reachable on this server, or over the VPN when the remote API is on.</Hint>
          <div style={{ display: 'flex', alignItems: 'start', gap: 4 }}>
            <Text size={200} font="monospace" className="selectable" style={{ wordBreak: 'break-all', flexGrow: 1 }}>/api/hooks/deploy/{a.name}/{a.deploy_token}</Text>
            <Button size="small" appearance="subtle" icon={<Copy20Regular />} aria-label="Copy the webhook path"
              onClick={() => act('Webhook path copied', () => navigator.clipboard.writeText(`/api/hooks/deploy/${a.name}/${a.deploy_token}`))} />
          </div>
        </Card>}
      </Grid>
      <TabList selectedValue={tab} onTabSelect={(_, d) => setTab(d.value as string)} style={{ margin: '16px 0' }}>
        <Tab value="overview">Overview</Tab><Tab value="deploys">Deploys</Tab><Tab value="logs">Runtime logs</Tab><Tab value="errors">Errors</Tab>{!!a.cron?.length && <Tab value="cron">Cron jobs</Tab>}
      </TabList>
      {tab === 'overview' && <AppOverview app={a} />}
      {tab === 'deploys' && (
        <div style={{ display: 'grid', gridTemplateColumns: 'minmax(260px, 1fr) 2fr', gap: 8 }}>
          <Card style={{ padding: 4, maxHeight: '60vh', overflowY: 'auto' }}>
            {!deploys.length && <Text style={{ padding: 12 }} block>No deploys yet.</Text>}
            {deploys.map(d => (
              <div key={d.id} {...clickable(() => setSelected(d.id))} aria-pressed={d.id === shown} style={{ padding: '8px 12px', borderRadius: 4, cursor: 'default', background: d.id === shown ? 'var(--subtle-selected)' : undefined }}>
                <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                  <Badge appearance="tint" color={STATUS[d.status] ?? 'informative'}>{d.status}</Badge>
                  <Text weight="semibold">{d.commit ?? d.id}</Text>
                  <span style={{ flexGrow: 1 }} />
                  {d.status === 'superseded' && d.image !== '' && <Button disabled={locked()} size="small" appearance="subtle" icon={<ArrowUndo20Regular />} title="Roll back to this deploy" aria-label="Roll back"
                    onClick={async e => { e.stopPropagation(); if (await confirmAsk(`Roll back ${name} to ${d.commit ?? d.id}?`, undefined, 'Roll back')) { setSelected(undefined); await act('Rollback started', () => post(`/api/apps/${name}/rollback/${d.id}`)); refresh() } }} />}
                </div>
                <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{ago(d.ts)} · {d.reason}</Text>
              </div>
            ))}
          </Card>
          <Output>{typeof log.data === 'string' ? log.data : 'Select a deploy'}</Output>
        </div>
      )}
      {tab === 'logs' && <Output>{runtime.error ?? (typeof runtime.data === 'string' ? runtime.data : 'Loading…')}</Output>}
      {tab === 'errors' && (errors.data?.length ? (
        <Card style={{ padding: 0 }}>
          <Table size="small" aria-label="Errors">
            <TableHeader><TableRow><TableHeaderCell style={{ width: 80 }}>Count</TableHeaderCell><TableHeaderCell>Message</TableHeaderCell><TableHeaderCell style={{ width: 220 }}>Last seen</TableHeaderCell></TableRow></TableHeader>
            <TableBody>{errors.data.map((e, i) => (
              <TableRow key={i}><TableCell>{e.count}</TableCell><TableCell><Text font="monospace" size={200} className="selectable">{e.message}</Text></TableCell><TableCell>{e.last.slice(0, 19).replace('T', ' ')}</TableCell></TableRow>
            ))}</TableBody>
          </Table>
        </Card>
      ) : <Empty title={errors.loading ? 'Scanning logs…' : 'No errors in recent logs'}>Lines mentioning errors, exceptions, panics or tracebacks in the last 2000 log lines of each instance show up here.</Empty>)}
      {tab === 'cron' && <>
        {(a.cron ?? []).map(c => (
          <Card key={c.name} style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 4 }}>
            <StatusDot ok={c.last_ok !== false} />
            <div style={{ flexGrow: 1 }}>
              <Text weight="semibold" block>{c.name} <Text size={200}>· every {c.every_minutes} min</Text></Text>
              <Text font="monospace" size={200}>{c.command}</Text>
            </div>
            <Text size={200}>{c.last_run ? `ran ${ago(c.last_run)}` : 'not run yet'}</Text>
            <Button size="small" onClick={() => act('Log loaded', async () => setCronLog({ job: c.name, text: await get(`/api/apps/${name}/logs?deploy=cron-${c.name}`) }))}>Last output</Button>
          </Card>
        ))}
        {cronLog && <><Section>{cronLog.job} · last output</Section><Output height="40vh">{cronLog.text}</Output></>}
      </>}
      <Section>Danger zone</Section>
      <Button disabled={locked()} icon={<Delete20Regular />} onClick={async () => { if (await confirmAsk(`Delete ${name}?`, 'Its containers, images and deploy history are removed.')) { await act(`Deleted ${name}`, () => post(`/api/apps/${name}/delete`)); onBack() } }}>Delete app</Button>
      {edit && <AppForm initial={edit} onClose={s => { setEdit(null); if (s) refresh() }} />}
    </Page>
  )
}

export default function Apps() {
  const { data, error, loading, refresh } = usePoll<App[]>('/api/apps', 4000)
  const status = usePoll<Record<string, { running: number; total: number }>>('/api/apps/status', 4000)
  const [sub, setSub] = useSubPage()
  const open = sub || null
  const setOpen = (name: string | null) => setSub(name ?? '')
  const [form, setForm] = useState(false)
  if (open) return <AppDetail name={open} onBack={() => { setOpen(null); refresh() }} />
  return (
    <Page title="Apps" actions={<>
      <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setForm(true)}>New app</Button>
    </>}>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : !data?.length ? (
        <Card><Empty icon={<Rocket24Regular />} title="Host your first app">Deploy from a Git repository or a Docker image. Builds, HTTPS and domains are handled for you.<Button appearance="primary" icon={<Add20Regular />} disabled={locked()} onClick={() => setForm(true)} style={{ marginTop: 8 }}>New app</Button></Empty></Card>
      ) : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Apps">
            <TableHeader><TableRow>
              <TableHeaderCell>App</TableHeaderCell><TableHeaderCell>URL</TableHeaderCell><TableHeaderCell>Environment</TableHeaderCell>
              <TableHeaderCell>Instances</TableHeaderCell><TableHeaderCell>Last deploy</TableHeaderCell>
            </TableRow></TableHeader>
            <TableBody>
              {data.map(a => {
                const st = status.data?.[a.name]
                const last = a.deploys[a.deploys.length - 1]
                return (
                  <TableRow key={a.name} {...clickable(() => setOpen(a.name))} role="row" style={{ cursor: 'default' }}>
                    <TableCell><StatusDot ok={!!st?.running} warn={last?.status === 'building'} label={last?.status === 'building' ? 'Building' : st?.running ? 'Running' : 'Not running'} /><Text weight="semibold">{a.name}</Text></TableCell>
                    <TableCell><Globe20Regular style={{ verticalAlign: 'middle', marginRight: 6 }} />{url(a)}</TableCell>
                    <TableCell>{a.environment}{a.preview_of && <Text size={200}> · from {a.preview_of}</Text>}</TableCell>
                    <TableCell>{st ? `${st.running}/${a.replicas}` : a.stopped ? 'stopped' : '0'}</TableCell>
                    <TableCell>{last ? <><Badge appearance="tint" color={STATUS[last.status]}>{last.status}</Badge> {ago(last.ts)}</> : '—'}</TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      {form && <AppForm initial={null} onClose={async saved => { setForm(false); if (saved) refresh() }} />}
    </Page>
  )
}

