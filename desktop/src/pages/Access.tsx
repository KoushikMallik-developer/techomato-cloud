import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Input, Option, Switch, Table,
  TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Delete20Regular, Key24Regular, ShieldLock24Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { del, post, usePoll } from '../api'
import { Card, Row, Section, ago, confirmAsk, promptAsk, useAction, Hint, exact, QrCode } from '../ui'

/** Two-step verification for the signed-in user. */
export function TwoFactor({ me, refresh }: { me?: { mfa?: boolean }; refresh: () => void }) {
  const act = useAction()
  const [setup, setSetup] = useState<{ secret: string; uri: string } | null>(null)
  const [code, setCode] = useState('')
  return (
    <Card style={{ display: 'flex', alignItems: 'center', gap: 16, marginBottom: 4 }}>
      <ShieldLock24Regular />
      <div style={{ flexGrow: 1 }}>
        <Text block>Two-step verification</Text>
        <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>
          {me?.mfa ? 'On — changes ask for an authenticator code every 15 minutes' : 'Ask for a code from an authenticator app before making changes'}
        </Text>
      </div>
      {me?.mfa
        ? <Button onClick={async () => { const c = await promptAsk('Enter a current code to turn off two-step verification', '', 'Turn off'); if (c) { await act('Two-step verification off', () => post('/api/mfa/disable', { code: c })); refresh() } }}>Turn off</Button>
        : <Button appearance="primary" onClick={() => act('Setup started', async () => setSetup(await post('/api/mfa/setup')))}>Set up</Button>}
      <Dialog open={!!setup} onOpenChange={(_, d) => !d.open && setSetup(null)}>
        <DialogSurface style={{ maxWidth: 480 }}>
          <DialogBody>
            <DialogTitle>Set up two-step verification</DialogTitle>
            <DialogContent>
              <Text block style={{ marginBottom: 8 }}>Scan this with Google Authenticator, Microsoft Authenticator or any TOTP app:</Text>
              {setup && <QrCode text={setup.uri} label="QR code for your authenticator app" />}
              <Text size={200} block style={{ color: tokens.colorNeutralForeground3 }}>Can't scan? Add an account and enter this key:</Text>
              <Text block font="monospace" weight="semibold" className="selectable" style={{ fontSize: 16, letterSpacing: 1, wordBreak: 'break-all', marginBottom: 12 }}>{setup?.secret.match(/.{1,4}/g)?.join(' ')}</Text>
              <Input aria-label="Verification code" placeholder="6-digit code from the app" value={code} onChange={(_, d) => setCode(d.value.replace(/\D/g, ''))}
                input={{ inputMode: 'numeric', autoComplete: 'one-time-code', maxLength: 6 }} style={{ width: '100%' }} />
            </DialogContent>
            <DialogActions>
              <Button onClick={() => setSetup(null)}>Cancel</Button>
              <Button appearance="primary" disabled={code.length < 6} onClick={async () => { if (await act('Two-step verification on', () => post('/api/mfa/enable', { code }))) { setSetup(null); setCode(''); refresh() } }}>Turn on</Button>
            </DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
    </Card>
  )
}

/** Admin-only: API keys, remote API, group roles and access history. */
export function AdminAccess() {
  const keys = usePoll('/api/keys', 0)
  const groups = usePoll<Record<string, string>>('/api/groups', 0)
  const access = usePoll<any[]>('/api/access', 30000)
  const act = useAction()
  const [newKey, setNewKey] = useState<string | null>(null)
  const [kname, setKname] = useState('')
  const [krole, setKrole] = useState('operator')
  const [group, setGroup] = useState('')
  const [grole, setGrole] = useState('operator')
  return (
    <>
      <Section>API keys</Section>
      <Card>
        <Hint style={{ marginBottom: 8 }}>
          For scripts, CI and other machines. Send the key as <code>Authorization: Bearer tc_…</code>. Keys work over the remote API, which only listens on the VPN.
        </Hint>
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 12 }}>
          <Key24Regular />
          <div style={{ flexGrow: 1 }}>
            <Text block>Remote API</Text>
            <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>http://{keys.data?.address} — reachable from VPN peers only</Text>
          </div>
          <Switch checked={!!keys.data?.remote_api} onChange={async (_, d) => { await act(d.checked ? 'Remote API on' : 'Remote API off', () => post('/api/keys/remote', { enabled: d.checked })); keys.refresh() }} />
        </div>
        {(keys.data?.keys ?? []).map((k: any) => (
          <div key={k.name} style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '4px 0' }}>
            <Text style={{ flexGrow: 1 }}>{k.name} <Text font="monospace" size={200}>{k.prefix}…</Text></Text>
            <Badge appearance="outline" color="informative">{k.role}</Badge>
            <Text size={200} style={{ width: 140 }}>{k.last_used ? `used ${ago(k.last_used)}` : 'never used'}</Text>
            <Button appearance="subtle" icon={<Delete20Regular />} aria-label="Revoke" onClick={async () => { if (await confirmAsk(`Revoke key ${k.name}?`, 'Anything using it stops working immediately.', 'Revoke')) { await act('Key revoked', () => del(`/api/keys/${k.name}`)); keys.refresh() } }} />
          </div>
        ))}
        <div style={{ display: 'flex', gap: 8, marginTop: 8 }}>
          <Input aria-label="Key name" placeholder="key name, e.g. github-ci" value={kname} onChange={(_, d) => setKname(d.value)} />
          <Dropdown aria-label="Key role" value={krole} selectedOptions={[krole]} onOptionSelect={(_, d) => setKrole(d.optionValue!)} style={{ minWidth: 120 }}>
            {['viewer', 'operator', 'admin'].map(r => <Option key={r}>{r}</Option>)}
          </Dropdown>
          <Button appearance="primary" disabled={!kname} onClick={() => act('Key created', async () => { const r = await post('/api/keys', { name: kname, role: krole }); setNewKey(r.key); setKname(''); keys.refresh() })}>Create key</Button>
        </div>
      </Card>

      <Section>Group roles</Section>
      <Card>
        <Hint style={{ marginBottom: 8 }}>Give everyone in an Ubuntu group a role. A person gets the highest of their own role and their groups' roles.</Hint>
        {Object.entries(groups.data ?? {}).map(([g, r]) => (
          <div key={g} style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '4px 0' }}>
            <Text style={{ flexGrow: 1 }}>{g}</Text><Badge appearance="outline" color="informative">{r}</Badge>
            <Button appearance="subtle" icon={<Delete20Regular />} aria-label="Remove" onClick={async () => { if (!await confirmAsk(`Remove the role for group ${g}?`, 'Its members fall back to their own user role.', 'Remove')) return; await act('Group removed', () => post('/api/groups', { group: g, role: '' })); groups.refresh() }} />
          </div>
        ))}
        <div style={{ display: 'flex', gap: 8, marginTop: 8 }}>
          <Input aria-label="Ubuntu group" placeholder="Ubuntu group, e.g. developers" value={group} onChange={(_, d) => setGroup(d.value)} />
          <Dropdown aria-label="Group role" value={grole} selectedOptions={[grole]} onOptionSelect={(_, d) => setGrole(d.optionValue!)} style={{ minWidth: 120 }}>
            {['viewer', 'operator', 'admin'].map(r => <Option key={r}>{r}</Option>)}
          </Dropdown>
          <Button disabled={!group} onClick={async () => { await act('Group role saved', () => post('/api/groups', { group, role: grole })); setGroup(''); groups.refresh() }}>Add</Button>
        </div>
      </Card>

      <Section>Sign-in history</Section>
      <Card style={{ padding: 0 }}>
        <Table size="small" aria-label="Sign-in history">
          <TableHeader><TableRow><TableHeaderCell style={{ width: 160 }}>When</TableHeaderCell><TableHeaderCell>Who</TableHeaderCell><TableHeaderCell>From</TableHeaderCell><TableHeaderCell>Role</TableHeaderCell></TableRow></TableHeader>
          <TableBody>
            {(access.data ?? []).map((e, i) => (
              <TableRow key={i}><TableCell title={exact(e.ts)}>{ago(e.ts)}</TableCell><TableCell>{e.user}</TableCell><TableCell>{e.via === 'api' ? 'API key (VPN)' : 'This server'}</TableCell><TableCell>{e.role}</TableCell></TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>

      <Dialog open={!!newKey} onOpenChange={(_, d) => !d.open && setNewKey(null)}>
        <DialogSurface style={{ maxWidth: 520 }}>
          <DialogBody>
            <DialogTitle>New API key</DialogTitle>
            <DialogContent>
              <Text block style={{ marginBottom: 8 }}>Copy it now — it is not shown again.</Text>
              <Row k="Key" v={newKey} mono />
            </DialogContent>
            <DialogActions><Button appearance="primary" onClick={() => setNewKey(null)}>Done</Button></DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
    </>
  )
}
