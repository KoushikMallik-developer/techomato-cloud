import {
  Badge, Button, Card, Input, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text,
} from '@fluentui/react-components'
import { ShieldCheckmark20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { post, usePoll } from '../api'
import { ErrorBar, Grid, Hint, Loading, Page, Row, Section, StatusDot, confirmAsk, useAction, locked } from '../ui'

/** Brute-force protection, SSH settings, operating system updates and a container vulnerability scan. */
export default function Security() {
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
  if (!data) return <Page title="Security">{error ? <ErrorBar error={error} onRetry={refresh} /> : <Loading />}</Page>
  const f = data.fail2ban
  return (
    <Page title="Security">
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
                <Button disabled={locked()} size="small" onClick={async () => { await act(`Unbanned ${ip}`, () => post('/api/security/unban', { ip })); refresh() }}>Unban</Button>
              </div>
            ))}
          </> : <Text>fail2ban is not running. Click Repair under System → Updates & repair to install it.</Text>}
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>SSH</Text>
          {!data.ssh.port && <Hint style={{ marginBottom: 8 }}>Could not read the SSH settings (is openssh-server installed?).</Hint>}
          <Row k="Port" v={data.ssh.port ?? '—'} />
          <Row k="Password login" v={data.ssh.password_auth === 'yes' ? <Badge color="warning">allowed</Badge> : data.ssh.password_auth ?? '—'} />
          <Row k="Root login" v={data.ssh.root_login === 'yes' ? <Badge color="danger">allowed</Badge> : data.ssh.root_login ?? '—'} />
          {data.ssh.password_auth === 'yes' && <Hint style={{ marginTop: 8 }}>Use SSH keys and set PasswordAuthentication no in /etc/ssh/sshd_config.</Hint>}
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Operating system updates</Text>
          <Row k="Pending" v={data.updates.pending} />
          <Row k="Security" v={data.updates.security ? <Badge color="danger">{data.updates.security}</Badge> : 0} />
          <Row k="Automatic security updates" v={data.unattended_upgrades ? 'On' : 'Off'} />
          {data.updates.installing && <Row k="Now" v="Installing updates…" />}
          {data.updates.pending > 0 && !data.updates.installing && <div style={{ display: 'flex', gap: 8, marginTop: 12, flexWrap: 'wrap' }}>
            <Button appearance="primary" disabled={locked()} onClick={async () => { if (await confirmAsk(`Install ${data.updates.pending} Ubuntu update${data.updates.pending === 1 ? '' : 's'} now?`, 'Updated services restart one by one; a kernel update takes effect at the next reboot.', 'Install')) { await act('Installing Ubuntu updates', () => post('/api/security/upgrade')); refresh() } }}>Install updates now</Button>
            <Button disabled={locked()} onClick={() => { location.hash = 'automation/new-system-update' }}>Schedule…</Button>
          </div>}
          <Hint style={{ marginTop: 8 }}>Schedule… sets up a task that installs all updates during a quiet hour.</Hint>
        </Card>
      </Grid>
      <Section>Vulnerability scan</Section>
      <Card>
        <Hint style={{ marginBottom: 8 }}>Checks a container image for known HIGH and CRITICAL vulnerabilities with Trivy. The first scan downloads the vulnerability database.</Hint>
        <div style={{ display: 'flex', gap: 8 }}>
          <Input aria-label="Image to scan" value={image} onChange={(_, d) => setImage(d.value)} placeholder="nginx:latest or tc-app-web:1712345678" style={{ flexGrow: 1 }} />
          <Button appearance="primary" icon={<ShieldCheckmark20Regular />} disabled={locked() || (!image || scanning)} onClick={run}>{scanning ? 'Scanning…' : 'Scan'}</Button>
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
          {scan.vulnerabilities.length > 300 && <Hint style={{ padding: '8px 12px' }}>Showing the first 300 of {scan.vulnerabilities.length}.</Hint>}
        </Card>}
      </>}
    </Page>
  )
}
