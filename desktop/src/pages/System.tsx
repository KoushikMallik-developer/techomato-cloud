import {
  Badge, Button, Dropdown, Field, Input, MessageBar, MessageBarBody, Option, Spinner, Tab, TabList, Text, Switch,
} from '@fluentui/react-components'
import { ArrowDownload20Regular, ArrowSync20Regular, Wrench20Regular } from '@fluentui/react-icons'
import { getVersion } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import { post, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Output, Page, Row, Section, confirmAsk, useAction, Hint, locked } from '../ui'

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
              ? <Button appearance="primary" icon={<ArrowDownload20Regular />} disabled={locked() || (busy)} onClick={async () => { await act('Update started', () => post('/api/system/update')); refresh() }}>Install update</Button>
              : <Button appearance="primary" icon={checking ? <Spinner size="tiny" /> : <ArrowSync20Regular />} disabled={locked() || (busy || checking)} onClick={check}>{checking ? 'Checking…' : 'Check for updates'}</Button>}
            <Button icon={<Wrench20Regular />} disabled={locked() || (busy)} onClick={async () => { if (await confirmAsk('Repair this installation?', 'Reinstalls missing packages, fixes permissions and restarts Core. Apps and data are not touched.', 'Repair')) { await act('Repair started', () => post('/api/system/repair')); refresh() } }}>Repair</Button>
          </div>
        </Card>
        <Card>
          <Text weight="semibold" block style={{ marginBottom: 8 }}>Roll back</Text>
          <Hint style={{ marginBottom: 8 }}>The five newest releases can be installed again. Rolling back reinstalls that release's packages; your data stays as it is.</Hint>
          <div style={{ display: 'flex', gap: 8 }}>
            <Dropdown aria-label="Release to roll back to" placeholder="Choose a release" value={rb} selectedOptions={[rb]} onOptionSelect={(_, d) => setRb(d.optionValue!)} style={{ flexGrow: 1, minWidth: 0 }}>
              {data.releases.filter((r: string) => r !== data.release).map((r: string) => <Option key={r}>{r}</Option>)}
            </Dropdown>
            <Button disabled={locked() || (!rb || busy)} onClick={async () => { if (await confirmAsk(`Roll back to ${rb}?`, undefined, 'Roll back')) { await act('Rollback started', () => post('/api/system/rollback', { release: rb })); refresh() } }}>Roll back</Button>
          </div>
        </Card>
      </Grid>
      {appVersion && data.version && appVersion !== data.version && !busy && <MessageBar intent="warning" style={{ marginTop: 8 }}><MessageBarBody>
        Techomato Cloud on the server is now {data.version}, but this window still runs {appVersion}. Close the app and open it again to load the new version.
      </MessageBarBody></MessageBar>}
      {busy && <MessageBar intent="info" style={{ marginTop: 8 }}><MessageBarBody><Spinner size="extra-tiny" style={{ display: 'inline-flex', marginRight: 8 }} />{data.updating ? 'Updating' : 'Repairing'} — Core restarts at the end, so this page may disconnect for a moment.</MessageBarBody></MessageBar>}
      {data.update_log && <>
        <Section>Last update log</Section>
        <Output height="40vh">{data.update_log}</Output>
      </>}
      {data.repair_log && <>
        <Section>Last server setup log (runs after each update, and on Repair)</Section>
        <Output height="40vh">{data.repair_log}</Output>
      </>}
    </>
  )
}

function Email() {
  const { data, refresh } = usePoll('/api/smtp', 0)
  const act = useAction()
  const [f, setF] = useState({ url: '', username: '', password: '', from: '', to: '', everything: false })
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
        <Field label="Default recipients" hint="Used by every alert that has no addresses of its own. Separate several with commas."><Input value={f.to} onChange={set('to')} /></Field>
        <Field hint="An email for every change made in the app, deploy, backup and task run, failed or not, and when a container crashes or restarts by itself. Checks that find nothing stay quiet. Expect many emails.">
          <Switch checked={!!f.everything} onChange={(_, d) => setF({ ...f, everything: d.checked })} label="Email me about everything, successes too" />
        </Field>
      </div>
      <div style={{ display: 'flex', gap: 8, marginTop: 16 }}>
        <Button disabled={locked()} appearance="primary" onClick={async () => { await act('Email settings saved', () => post('/api/smtp', f)); refresh() }}>Save</Button>
        <Button disabled={!data?.url} onClick={() => act('Test email sent', () => post('/api/smtp/test'))}>Send test email</Button>
      </div>
    </Card>
  )
}

export default function System() {
  // a tab saved by an older version (security) falls back to the first one
  const [tab, setTab] = useState(() => { try { return localStorage.getItem('sys-tab') === 'email' ? 'email' : 'updates' } catch { return 'updates' } })
  const pick = (t: string) => { setTab(t); try { localStorage.setItem('sys-tab', t) } catch { /* ignore */ } }
  return (
    <Page title="System">
      <TabList selectedValue={tab} onTabSelect={(_, d) => pick(d.value as string)} style={{ marginBottom: 16 }}>
        <Tab value="updates">Updates & repair</Tab><Tab value="email">Email alerts</Tab>
      </TabList>
      {tab === 'updates' && <Updates />}
      {tab === 'email' && <Email />}
    </Page>
  )
}
