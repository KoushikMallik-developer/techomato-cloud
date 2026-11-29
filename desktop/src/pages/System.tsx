import {
  Badge, Button, Dropdown, Field, Input, MessageBar, MessageBarBody, Option, Spinner, Tab, TabList, Table, TableBody, TableCell,
  TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { ArrowDownload20Regular, ArrowSync20Regular, ShieldCheckmark20Regular, Wrench20Regular } from '@fluentui/react-icons'
import { getVersion } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { post, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Output, Page, Row, Section, StatusDot, confirmAsk, useAction } from '../ui'

function Updates() {
  const { data, error, refresh } = usePoll('/api/system/updates', 5000)
  const act = useAction()
  const [rb, setRb] = useState('')
  const [checking, setChecking] = useState(false)
  const [appVersion, setAppVersion] = useState<string | null>(null)
  useEffect(() => { if (isTauri()) getVersion().then(setAppVersion).catch(() => {}) }, [])
  const check = async () => { setChecking(true); await act('Checked for updates', () => post('/api/system/updates/check')); setChecking(false); refresh() }
  if (!data) return error ? <ErrorBar error={error} onRetry={refresh} /> : <Loading />
  const busy = data.updating || data.repairing
  return (
    <>
      <Grid min={340}>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Techomato Cloud</Text>
          <Row k="Core version" v={data.version} />
          <Row k="Installed release" v={data.release ?? 'unknown'} mono />
          {appVersion && <Row k="This app" v={appVersion} />}
          <Row k="Updates" v={data.available ? <Badge color="brand">{data.latest ? `Version ${data.latest} available` : 'Update available'}</Badge> : data.available === 0 ? 'Up to date' : 'Unknown'} />
          <Row k="Signed releases only" v={data.signed_only ? 'Required' : 'Not required'} />
          <div style={{ display: 'flex', gap: 8, marginTop: 12 }}>
            {data.available
              ? <Button appearance="primary" icon={<ArrowDownload20Regular />} disabled={busy} onClick={async () => { await act('Update started', () => post('/api/system/update')); refresh() }}>Install update</Button>
              : <Button appearance="primary" icon={checking ? <Spinner size="tiny" /> : <ArrowSync20Regular />} disabled={busy || checking} onClick={check}>{checking ? 'Checking…' : 'Check for updates'}</Button>}
            <Button icon={<Wrench20Regular />} disabled={busy} onClick={async () => { if (await confirmAsk('Repair this installation?', 'Reinstalls missing packages, fixes permissions and restarts Core. Apps and data are not touched.', 'Repair')) { await act('Repair started', () => post('/api/system/repair')); refresh() } }}>Repair</Button>
          </div>
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Roll back</Text>
          <Text size={200} block style={{ color: tokens.colorNeutralForeground3, marginBottom: 8 }}>The five newest releases can be installed again. Rolling back reinstalls that release's packages; your data stays as it is.</Text>
          <div style={{ display: 'flex', gap: 8 }}>
            <Dropdown aria-label="Release to roll back to" placeholder="Choose a release" value={rb} selectedOptions={[rb]} onOptionSelect={(_, d) => setRb(d.optionValue!)} style={{ flexGrow: 1, minWidth: 0 }}>
              {data.releases.filter((r: string) => r !== data.release).map((r: string) => <Option key={r}>{r}</Option>)}
            </Dropdown>
            <Button disabled={!rb || busy} onClick={async () => { if (await confirmAsk(`Roll back to ${rb}?`, undefined, 'Roll back')) { await act('Rollback started', () => post('/api/system/rollback', { release: rb })); refresh() } }}>Roll back</Button>
          </div>
        </Card>
      </Grid>
      {appVersion && data.version && appVersion !== data.version && !busy && <MessageBar intent="warning" style={{ marginTop: 8 }}><MessageBarBody>
        Techomato Cloud on the server is now {data.version}, but this window still runs {appVersion}. Close the app and open it again to load the new version.
      </MessageBarBody></MessageBar>}
      {busy && <MessageBar intent="info" style={{ marginTop: 8 }}><MessageBarBody><Spinner size="extra-tiny" style={{ display: 'inline-flex', marginRight: 8 }} />{data.updating ? 'Updating' : 'Repairing'} — Core restarts at the end, so this page may disconnect for a moment.</MessageBarBody></MessageBar>}
      {(data.update_log || data.repair_log) && <>
        <Section>Last {data.repair_log && !data.update_log ? 'repair' : 'update'} log</Section>
        <Output height="40vh">{data.update_log || data.repair_log}</Output>
      </>}
    </>
  )
}

function Security() {
  const { data, error, refresh } = usePoll('/api/security', 30000)
  const act = useAction()
  const [image, setImage] = useState('')
  const [scan, setScan] = useState<any>(null)
  const [scanning, setScanning] = useState(false)
  const run = async () => {
    setScanning(true); setScan(null)
    await act('Scan finished', async () => setScan(await post('/api/security/scan', { image })))
    setScanning(false)
  }
  if (!data) return error ? <ErrorBar error={error} onRetry={refresh} /> : <Loading />
  const f = data.fail2ban
  return (
    <>
      <Grid min={300}>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Brute-force protection</Text>
          {f ? <>
            <Row k="fail2ban (SSH)" v={<><StatusDot ok />active</>} />
            <Row k="Banned now" v={f.currently_banned} />
            <Row k="Banned in total" v={f.total_banned} />
            {(f.banned_ips ?? []).map((ip: string) => (
              <div key={ip} style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Text font="monospace" style={{ flexGrow: 1 }}>{ip}</Text>
                <Button size="small" onClick={async () => { await act(`Unbanned ${ip}`, () => post('/api/security/unban', { ip })); refresh() }}>Unban</Button>
              </div>
            ))}
          </> : <Text>fail2ban is not running. Run Repair on the Updates tab to install it.</Text>}
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>SSH</Text>
          <Row k="Port" v={data.ssh.port ?? '—'} />
          <Row k="Password login" v={data.ssh.password_auth === 'yes' ? <Badge color="warning">allowed</Badge> : data.ssh.password_auth ?? '—'} />
          <Row k="Root login" v={data.ssh.root_login === 'yes' ? <Badge color="danger">allowed</Badge> : data.ssh.root_login ?? '—'} />
          {data.ssh.password_auth === 'yes' && <Text size={200} block style={{ marginTop: 8, color: tokens.colorNeutralForeground3 }}>Use SSH keys and set PasswordAuthentication no in /etc/ssh/sshd_config.</Text>}
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Operating system updates</Text>
          <Row k="Pending" v={data.updates.pending} />
          <Row k="Security" v={data.updates.security ? <Badge color="danger">{data.updates.security}</Badge> : 0} />
          <Row k="Automatic security updates" v={data.unattended_upgrades ? 'On' : 'Off'} />
          {data.updates.installing && <Row k="Now" v="Installing updates…" />}
          <Text size={200} block style={{ marginTop: 8, color: tokens.colorNeutralForeground3 }}>Schedule an "Install Ubuntu updates" task in Automation to install all updates during a quiet hour.</Text>
        </Card>
      </Grid>
      <Section>Vulnerability scan</Section>
      <Card>
        <Text size={200} block style={{ marginBottom: 8, color: tokens.colorNeutralForeground3 }}>Checks a container image for known HIGH and CRITICAL vulnerabilities with Trivy. The first scan downloads the vulnerability database.</Text>
        <div style={{ display: 'flex', gap: 8 }}>
          <Input aria-label="Image to scan" value={image} onChange={(_, d) => setImage(d.value)} placeholder="nginx:latest or tc-app-web:1712345678" style={{ flexGrow: 1 }} />
          <Button appearance="primary" icon={<ShieldCheckmark20Regular />} disabled={!image || scanning} onClick={run}>{scanning ? 'Scanning…' : 'Scan'}</Button>
        </div>
      </Card>
      {scan && <>
        <Text block style={{ margin: '12px 0' }}>
          {scan.total === 0 ? 'No high or critical vulnerabilities found.' : <><Badge color="danger">{scan.critical} critical</Badge> <Badge color="warning">{scan.high} high</Badge></>}
        </Text>
        {scan.total > 0 && <Card style={{ padding: 0 }}>
          <Table size="small" aria-label="Vulnerabilities">
            <TableHeader><TableRow><TableHeaderCell>CVE</TableHeaderCell><TableHeaderCell>Package</TableHeaderCell><TableHeaderCell>Installed</TableHeaderCell><TableHeaderCell>Fixed in</TableHeaderCell><TableHeaderCell>Severity</TableHeaderCell></TableRow></TableHeader>
            <TableBody>
              {scan.vulnerabilities.slice(0, 300).map((v: any, i: number) => (
                <TableRow key={i} title={v.title}>
                  <TableCell>{v.id}</TableCell><TableCell>{v.package}</TableCell><TableCell>{v.installed}</TableCell><TableCell>{v.fixed || '—'}</TableCell>
                  <TableCell><Badge color={v.severity === 'CRITICAL' ? 'danger' : 'warning'}>{v.severity}</Badge></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>}
      </>}
    </>
  )
}

function Email() {
  const { data, refresh } = usePoll('/api/smtp', 0)
  const act = useAction()
  const [f, setF] = useState({ url: '', username: '', password: '', from: '', to: '' })
  useEffect(() => { if (data) setF(data) }, [data])
  const set = (k: keyof typeof f) => (_: unknown, d: { value: string }) => setF({ ...f, [k]: d.value })
  return (
    <Card style={{ maxWidth: 640 }}>
      <Text block style={{ marginBottom: 12 }}>Alerts, uptime checks and task failures can be emailed. Use your mail provider's SMTP settings.</Text>
      <div style={{ display: 'grid', gap: 12 }}>
        <Field label="SMTP server" hint="smtps://smtp.example.com:465 or smtp://smtp.example.com:587"><Input value={f.url} onChange={set('url')} /></Field>
        <Field label="Username"><Input value={f.username} onChange={set('username')} /></Field>
        <Field label="Password"><Input type="password" value={f.password} onChange={set('password')} /></Field>
        <Field label="From address"><Input value={f.from} onChange={set('from')} placeholder="cloud@example.com" /></Field>
        <Field label="Send to" hint="Separate several addresses with commas"><Input value={f.to} onChange={set('to')} /></Field>
      </div>
      <div style={{ display: 'flex', gap: 8, marginTop: 16 }}>
        <Button appearance="primary" onClick={async () => { await act('Email settings saved', () => post('/api/smtp', f)); refresh() }}>Save</Button>
        <Button disabled={!data?.url} onClick={() => act('Test email sent', () => post('/api/smtp/test'))}>Send test email</Button>
      </div>
    </Card>
  )
}

export default function System() {
  const [tab, setTab] = useState(() => { try { return localStorage.getItem('sys-tab') || 'updates' } catch { return 'updates' } })
  const pick = (t: string) => { setTab(t); try { localStorage.setItem('sys-tab', t) } catch { /* ignore */ } }
  return (
    <Page title="System">
      <TabList selectedValue={tab} onTabSelect={(_, d) => pick(d.value as string)} style={{ marginBottom: 16 }}>
        <Tab value="updates">Updates & repair</Tab><Tab value="security">Security</Tab><Tab value="email">Email</Tab>
      </TabList>
      {tab === 'updates' && <Updates />}
      {tab === 'security' && <Security />}
      {tab === 'email' && <Email />}
    </Page>
  )
}
