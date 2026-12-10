import { Button, Field, Input, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea, tokens } from '@fluentui/react-components'
import { ArrowDownload20Regular, ArrowUpload20Regular, CloudArrowUp24Regular, ShieldCheckmark20Regular } from '@fluentui/react-icons'
import { useEffect, useState } from 'react'
import { post, usePoll } from '../api'
import { everyLabel } from './Automation'
import { Card, Empty, ErrorBar, Grid, Loading, Output, Page, Row, Section, StatusDot, ago, promptAsk, useAction, locked } from '../ui'

type Snapshot = { short_id: string; id: string; time: string; paths: string[]; hostname: string; summary?: { total_bytes_processed?: number } }

export default function Backups() {
  const { data, error, loading, refresh } = usePoll('/api/backups', 5000)
  const schedule = (usePoll<{ tasks: any[] }>('/api/tasks', 30000).data?.tasks ?? []).filter(t => t.kind === 'backup' && t.enabled)
  const act = useAction()
  const [f, setF] = useState({ repo: '', password: '', paths: '', excludes: '', env: '', keep_daily: '7', keep_weekly: '4', keep_monthly: '6' })
  const [check, setCheck] = useState<string | null>(null)
  const c = data?.config
  useEffect(() => {
    if (!c) return
    setF(x => x.repo ? x : {
      repo: c.repo, password: c.password, paths: (c.paths.length ? c.paths : data.default_paths).join('\n'), excludes: c.excludes.join('\n'),
      env: c.env.map((k: string) => `${k}=`).join('\n'),
      keep_daily: String(c.keep_daily || 7), keep_weekly: String(c.keep_weekly || 4), keep_monthly: String(c.keep_monthly || 6),
    })
  }, [c]) // eslint-disable-line react-hooks/exhaustive-deps
  const lines = (s: string) => s.split('\n').map(x => x.trim()).filter(Boolean)
  const save = () => act('Backup settings saved', () => post('/api/backups', {
    repo: f.repo, password: f.password, paths: lines(f.paths), excludes: lines(f.excludes),
    env: Object.fromEntries(lines(f.env).filter(l => l.includes('=')).map(l => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)])),
    keep_daily: +f.keep_daily, keep_weekly: +f.keep_weekly, keep_monthly: +f.keep_monthly,
  })).then(refresh)
  const snaps: Snapshot[] = [...(data?.snapshots ?? [])].reverse()

  if (loading && !data) return <Page title="Backups"><Loading /></Page>
  return (
    <Page title="Backups" actions={c?.repo && <>
      <Button disabled={locked()} icon={<ShieldCheckmark20Regular />} onClick={async () => { setCheck('Verifying…'); try { setCheck((await post('/api/backups/check')).output) } catch (e) { setCheck(String(e)) } }}>Verify</Button>
      <Button appearance="primary" icon={<ArrowUpload20Regular />} disabled={locked() || (c.running)} onClick={() => act('Backup started', () => post('/api/backups/run')).then(refresh)}>{c.running ? 'Backing up…' : 'Back up now'}</Button>
    </>}>
      <ErrorBar error={error} onRetry={refresh} />
      {c?.repo && (
        <Card style={{ marginBottom: 8 }}>
          <Row k="Last backup" v={<><StatusDot ok={!c.running && !!c.last_result && !/^(Failed|Saved with warnings)/.test(c.last_result)} warn={c.running || !!c.last_result?.startsWith('Saved with warnings')} bad={!c.running && !!c.last_result?.startsWith('Failed')} />{c.running ? 'running now' : ago(c.last_run)}</>} />
          <Row k="Result" v={c.last_result || '—'} />
          <Row k="Snapshots" v={snaps.length} />
          <Row k="Schedule" v={schedule.length
            ? schedule.map(t => `${everyLabel(t.every_minutes).toLowerCase()} (${t.name})`).join(', ')
            : <>Not scheduled <Button size="small" appearance="transparent" onClick={() => { location.hash = 'automation' }}>Schedule in Automation</Button></>} />
        </Card>
      )}
      {check && <div style={{ marginBottom: 8 }}><Output height="160px">{check}</Output></div>}

      <Section>Snapshots</Section>
      {!snaps.length ? <Card><Empty icon={<CloudArrowUp24Regular />} title={c?.repo ? 'No snapshots yet' : 'Set up backups below'}>Encrypted, compressed and incremental — only changes are uploaded. Databases from the Databases page are dumped first so their copies are consistent.</Empty></Card> : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Snapshots">
            <TableHeader><TableRow><TableHeaderCell>Snapshot</TableHeaderCell><TableHeaderCell>Time</TableHeaderCell><TableHeaderCell>Paths</TableHeaderCell><TableHeaderCell style={{ width: 120 }} /></TableRow></TableHeader>
            <TableBody>
              {snaps.map(s => (
                <TableRow key={s.id}>
                  <TableCell><Text font="monospace">{s.short_id}</Text></TableCell>
                  <TableCell>{new Date(s.time).toLocaleString()}</TableCell>
                  <TableCell><Text size={200}>{s.paths.join(', ')}</Text></TableCell>
                  <TableCell>
                    <Button disabled={locked()} size="small" icon={<ArrowDownload20Regular />} onClick={async () => {
                      const target = await promptAsk('Restore into folder (existing files are not touched)', `/var/lib/techomato/restore/${s.short_id}`, 'Restore')
                      if (target) act(`Restored into ${target}: copy back what you need`, async () => { const r = await post('/api/backups/restore', { snapshot: s.short_id, target }); return r })
                    }}>Restore</Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}

      <Section>Settings</Section>
      <Card style={{ display: 'grid', gap: 12 }}>
        <Grid min={300}>
          <Field style={{ alignSelf: 'start' }} label="Repository" hint="A local path (/mnt/backup/techomato), or s3:…, b2:…, sftp:user@host:/path, rest:https://…">
            <Input value={f.repo} onChange={(_, d) => setF({ ...f, repo: d.value })} />
          </Field>
          <Field style={{ alignSelf: 'start' }} label="Encryption password" hint="Keep a copy somewhere safe — backups can't be restored without it">
            <Input type="password" value={f.password} onChange={(_, d) => setF({ ...f, password: d.value })} />
          </Field>
        </Grid>
        <Grid min={300}>
          <Field label="What to back up" hint="One path per line"><Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} rows={5} value={f.paths} onChange={(_, d) => setF({ ...f, paths: d.value })} /></Field>
          <Field label="Exclude" hint="Patterns, one per line"><Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} rows={5} value={f.excludes} onChange={(_, d) => setF({ ...f, excludes: d.value })} placeholder={'*.tmp\n/home/*/.cache'} /></Field>
        </Grid>
        <Field label="Storage credentials" hint="For remote destinations, e.g. AWS_ACCESS_KEY_ID=… (saved values stay hidden; leave empty to keep)">
          <Textarea rows={3} value={f.env} onChange={(_, d) => setF({ ...f, env: d.value })} textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} />
        </Field>
        <div style={{ display: 'flex', gap: 12, alignItems: 'end', flexWrap: 'wrap' }}>
          <Field label="Keep daily"><Input type="number" value={f.keep_daily} onChange={(_, d) => setF({ ...f, keep_daily: d.value })} /></Field>
          <Field label="Keep weekly"><Input type="number" value={f.keep_weekly} onChange={(_, d) => setF({ ...f, keep_weekly: d.value })} /></Field>
          <Field label="Keep monthly"><Input type="number" value={f.keep_monthly} onChange={(_, d) => setF({ ...f, keep_monthly: d.value })} /></Field>
          <span style={{ flexGrow: 1 }} />
          <Button appearance="primary" disabled={locked() || (!f.repo || !f.password)} onClick={save}>Save</Button>
        </div>
        <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>To change when backups run, edit the Back up the server task under Automation. Virtual machines and databases inside containers or catalog apps are copied as they run, so their copy may not restore cleanly: stop them first for a backup you must rely on.</Text>
      </Card>
    </Page>
  )
}
