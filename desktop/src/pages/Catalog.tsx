import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, MessageBar, MessageBarBody,
  Spinner, Switch, Text, tokens,
} from '@fluentui/react-components'
import { useState } from 'react'
import { post, usePoll } from '../api'
import DnsChoice from './DnsChoice'
import ReachSelect, { type Reach, REACH } from './Reach'
import { Card, ErrorBar, Grid, Loading, Page, Row, Section } from '../ui'

type Tpl = { id: string; name: string; category: string; description: string; port: number; domains: boolean; host_network: boolean; recording: boolean }
type Installed = { name: string; template: string; domain: string; https: boolean; port: number; reach?: Reach | ''; recording?: boolean }

function Install({ t, onClose }: { t: Tpl; onClose: (done: boolean) => void }) {
  const [name, setName] = useState(t.id)
  const [domain, setDomain] = useState('')
  const [https, setHttps] = useState(true)
  const [port, setPort] = useState(String(t.port))
  const [reach, setReach] = useState<Reach>('both')
  const [dns, setDns] = useState('')
  const [recording, setRecording] = useState(false)
  const [keep, setKeep] = useState('30')
  const [backup, setBackup] = useState(false)
  const choosable = !t.host_network || t.recording
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string>()
  const [result, setResult] = useState<any>(null)
  const go = async () => {
    setBusy(true); setError(undefined)
    try { setResult(await post(`/api/catalog/${t.id}`, { name, domain, https, port: +port, reach: choosable ? reach : '', dns: domain ? dns : '', recording, keep_days: Number(keep) || 0, backup_recordings: backup })) } catch (e) { setError(String(e instanceof Error ? e.message : e)) }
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
              {!!Object.keys(result.credentials).length && <Text size={200} style={{ color: tokens.colorPaletteMarigoldForeground1 }}>Save these now — they are not shown again.</Text>}
              <MessageBar intent="info"><MessageBarBody>{result.notes} The image downloads first, so give it a minute.</MessageBarBody></MessageBar>
            </> : <>
              <Field label="Name" hint="Lowercase letters, digits and dashes"><Input value={name} onChange={(_, d) => setName(d.value.toLowerCase())} /></Field>
              {t.domains ? <>
                {!t.host_network && <Field label="Port on this server" hint="Reach it at http://<server-ip>:port on your network or VPN"><Input type="number" value={port} onChange={(_, d) => setPort(d.value)} /></Field>}
                <Field label="Domain (optional)" hint={`Point ${reach === 'ipv6' ? 'an AAAA record' : reach === 'ipv4' ? 'an A record' : 'A and/or AAAA records'} at this server first`}><Input value={domain} onChange={(_, d) => setDomain(d.value)} placeholder={`${t.id}.example.com`} /></Field>
                {domain && <Switch checked={https} onChange={(_, d) => setHttps(d.checked)} label="Automatic HTTPS (Let's Encrypt)" />}
                {domain && <DnsChoice domains={[domain]} value={dns} onChange={setDns} />}
              </> : <Text size={200}>Runs on the host network on port {t.port}, on IPv4 and IPv6. Open the port under Network → Custom ports to choose which.</Text>}
              {choosable && <ReachSelect value={reach} onChange={setReach} />}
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
              <Button appearance="primary" disabled={!name || busy} icon={busy ? <Spinner size="tiny" /> : undefined} onClick={go}>{busy ? 'Installing…' : 'Install'}</Button>
            </>}
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export default function Catalog() {
  const { data, error, loading, refresh } = usePoll<{ templates: Tpl[]; installed: Installed[] }>('/api/catalog', 0)
  const [pick, setPick] = useState<Tpl | null>(null)
  if (loading && !data) return <Page title="App catalog"><Loading /></Page>
  const installed = data?.installed ?? []
  const byId = Object.fromEntries((data?.templates ?? []).map(t => [t.id, t]))
  return (
    <Page title="App catalog">
      <ErrorBar error={error} onRetry={refresh} />
      <Text block style={{ color: tokens.colorNeutralForeground3, marginBottom: 12 }}>
        Install popular self-hosted services in one click. Each runs as a compose project — manage, update or remove it in Containers → Compose. Data lives in /srv/apps, which the default backup covers.
      </Text>
      <Grid min={280}>
        {(data?.templates ?? []).map(t => {
          const count = installed.filter(i => i.template === t.id).length
          return (
            <Card key={t.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Text weight="semibold" size={400} style={{ flexGrow: 1 }}>{t.name}</Text>
                <Badge appearance="outline">{t.category}</Badge>
              </div>
              <Text size={200} style={{ color: tokens.colorNeutralForeground2, flexGrow: 1 }}>{t.description}</Text>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 6 }}>
                {count > 0 && <Badge color="success" appearance="tint">installed{count > 1 ? ` ×${count}` : ''}</Badge>}
                <span style={{ flexGrow: 1 }} />
                <Button appearance={count ? 'secondary' : 'primary'} onClick={() => setPick(t)}>{count ? 'Install another' : 'Install'}</Button>
              </div>
            </Card>
          )
        })}
      </Grid>
      {!!installed.length && <>
        <Section>Installed</Section>
        <Card>
          {installed.map(i => (
            <Row key={i.name} k={`${i.name} · ${byId[i.template]?.name ?? i.template}`}
              v={`${i.domain ? `${i.https ? 'https' : 'http'}://${i.domain}` : `port ${i.template === 'homeassistant' ? 8123 : i.template === 'livekit' ? 7880 : i.port}`} · ${REACH[i.reach || 'both']}${i.recording ? ' · recording' : ''}`} mono />
          ))}
        </Card>
      </>}
      {pick && <Install t={pick} onClose={done => { setPick(null); if (done) refresh() }} />}
    </Page>
  )
}
