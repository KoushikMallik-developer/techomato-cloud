import {
  Badge, Button, Dropdown, Input, Option, Radio, RadioGroup, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, tokens,
} from '@fluentui/react-components'
import { Color24Regular, Delete20Regular, Info24Regular, People24Regular, PlugConnected24Regular } from '@fluentui/react-icons'
import { useContext, useEffect, useState, type ReactNode } from 'react'
import { api, post, usePoll } from '../api'
import { ThemeMode, type Mode } from '../main'
import { Card, Page, Section, ago, confirmAsk, useAction, exact } from '../ui'
import { AdminAccess, TwoFactor } from './Access'

declare const __APP_VERSION__: string

function SettingRow({ icon, title, sub, children }: { icon: ReactNode; title: string; sub?: string; children?: ReactNode }) {
  return (
    <Card style={{ display: 'flex', alignItems: 'center', gap: 16, marginBottom: 4, minHeight: 36 }}>
      {icon}
      <div style={{ flexGrow: 1 }}>
        <Text block>{title}</Text>
        {sub && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{sub}</Text>}
      </div>
      {children}
    </Card>
  )
}

const ROLE_HELP: Record<string, string> = {
  admin: 'Everything, including users, firewall, VPN, storage and backups',
  operator: 'Deploy and manage apps, databases, containers and VMs',
  viewer: 'Read-only; secrets are hidden',
}

function Users({ me }: { me: { user: string; role: string } | undefined }) {
  const { data, refresh } = usePoll<{ users: Record<string, string> }>('/api/users', 0)
  const audit = usePoll<{ ts: number; user: string; method: string; path: string; status: number }[]>(me?.role === 'admin' ? '/api/audit' : null, 10000)
  const act = useAction()
  const [name, setName] = useState('')
  const [role, setRole] = useState('operator')
  const users = Object.entries(data?.users ?? {})
  // with nobody listed, everyone in the techomato group is an admin; the first entry must keep one
  const first = !!data && users.length === 0
  useEffect(() => { if (first) setRole('admin') }, [first])
  const isAdmin = me?.role === 'admin'
  const save = async (u: string, r: string, was: string) => {
    if (was === 'admin' && r !== 'admin' && !await confirmAsk(`Make ${u} ${r === 'operator' ? 'an operator' : 'a viewer'}?`, `${u} can no longer change ${r === 'viewer' ? 'anything' : 'users, the firewall, storage, backups or system settings'}.`, 'Change role')) return
    act(`${u} is now ${r}`, () => post('/api/users', { username: u, role: r })).then(refresh)
  }
  // the only admin can't be demoted or removed: Core refuses, so don't offer it
  const soleAdmin = (u: string, r: string) => r === 'admin' && users.filter(([, x]) => x === 'admin').length === 1 && !!u
  return (
    <>
      <Section>Users & access</Section>
      <Card style={{ padding: 0 }}>
        <Text block size={200} style={{ padding: '12px 16px', color: tokens.colorNeutralForeground3 }}>
          People sign in to Ubuntu as usual; Techomato recognises their Linux account. Add an account to the techomato group to give it access, then choose its role here. Accounts not listed are viewers.
        </Text>
        <Table aria-label="Users">
          <TableHeader><TableRow><TableHeaderCell>Ubuntu account</TableHeaderCell><TableHeaderCell>Role</TableHeaderCell><TableHeaderCell style={{ width: 150 }} /></TableRow></TableHeader>
          <TableBody>
            {users.map(([u, r]) => (
              <TableRow key={u}>
                <TableCell>{u} {u === me?.user && <Badge appearance="tint" color="informative">you</Badge>}</TableCell>
                <TableCell>
                  <Dropdown aria-label={`Role for ${u}`} disabled={!isAdmin || soleAdmin(u, r)} title={soleAdmin(u, r) ? 'The only admin: make someone else admin first' : undefined} value={r} selectedOptions={[r]} onOptionSelect={(_, d) => save(u, d.optionValue!, r)} style={{ minWidth: 140 }}>
                    {Object.keys(ROLE_HELP).map(x => <Option key={x} value={x} text={x}>{x} — {ROLE_HELP[x]}</Option>)}
                  </Dropdown>
                </TableCell>
                <TableCell><div style={{ display: 'flex', alignItems: 'center', gap: 4, whiteSpace: 'nowrap' }}>{isAdmin && !soleAdmin(u, r) && <Button appearance="subtle" icon={<Delete20Regular />} aria-label={`Remove ${u}`}
                  onClick={async () => await confirmAsk(`Remove ${u}?`, 'They become a viewer.', 'Remove') && act('Removed', () => api('DELETE', `/api/users/${u}`)).then(refresh)} />}
                  {isAdmin && u !== me?.user && <Button appearance="subtle" size="small"
                    onClick={async () => await confirmAsk(`Reset two-step verification for ${u}?`, 'Use this when someone loses their phone. They can set it up again.', 'Reset') && act('Two-step verification reset', () => api('DELETE', `/api/users/${u}/mfa`))}>Reset 2FA</Button>}</div></TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {isAdmin && (
          <div style={{ display: 'flex', gap: 8, padding: 16 }}>
            <Input aria-label="Ubuntu username" placeholder="Ubuntu username" value={name} onChange={(_, d) => setName(d.value)} />
            <Dropdown aria-label="Role" value={role} selectedOptions={[role]} onOptionSelect={(_, d) => setRole(d.optionValue!)} style={{ minWidth: 140 }}>
              {Object.keys(ROLE_HELP).map(x => <Option key={x}>{x}</Option>)}
            </Dropdown>
            <Button appearance="primary" disabled={!name} onClick={() => { save(name, role, ''); setName('') }}>Add</Button>
          </div>
        )}
        {isAdmin && first && <Text block size={200} style={{ padding: '0 16px 16px', color: tokens.colorNeutralForeground3 }}>Add yourself as admin first. Until someone is listed here, every member of the techomato group is an admin.</Text>}
      </Card>
      {isAdmin && <>
        <Section>Audit log</Section>
        <Card style={{ padding: 0, maxHeight: 360, overflowY: 'auto' }}>
          <Table size="small" aria-label="Audit log">
            <TableHeader><TableRow><TableHeaderCell style={{ width: 160 }}>When</TableHeaderCell><TableHeaderCell style={{ width: 140 }}>Who</TableHeaderCell><TableHeaderCell>Action</TableHeaderCell><TableHeaderCell style={{ width: 90 }}>Result</TableHeaderCell></TableRow></TableHeader>
            <TableBody>
              {(audit.data ?? []).map((e, i) => (
                <TableRow key={i}>
                  <TableCell title={exact(e.ts)}>{ago(e.ts)}</TableCell><TableCell>{e.user}</TableCell>
                  <TableCell><Text font="monospace" size={200}>{e.method} {e.path}</Text></TableCell>
                  <TableCell><Badge appearance="tint" color={e.status < 300 ? 'success' : e.status === 403 ? 'warning' : 'danger'}>{e.status}</Badge></TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {!audit.data?.length && <Text block style={{ padding: 16 }}>No changes recorded yet.</Text>}
        </Card>
      </>}
    </>
  )
}

export default function Settings() {
  const { mode, setMode } = useContext(ThemeMode)
  const health = usePoll('/api/health', 5000)
  const me = usePoll<{ user: string; role: string; mfa?: boolean }>('/api/me', 0)
  return (
    <Page title="Settings">
      <SettingRow icon={<Color24Regular />} title="App theme" sub="Choose light, dark, or match Ubuntu">
        <RadioGroup layout="horizontal" value={mode} onChange={(_, d) => setMode(d.value as Mode)}>
          <Radio value="light" label="Light" /><Radio value="dark" label="Dark" /><Radio value="system" label="System" />
        </RadioGroup>
      </SettingRow>
      <SettingRow icon={<People24Regular />} title={me.data ? `Signed in as ${me.data.user}` : 'Account'} sub={me.data ? ROLE_HELP[me.data.role] : undefined}>
        {me.data && <Badge appearance="tint" color="informative">{me.data.role}</Badge>}
      </SettingRow>
      <SettingRow icon={<PlugConnected24Regular />} title="Techomato Core"
        sub={health.error ? `Not reachable — ${health.error}` : `Version ${health.data?.version ?? '…'} · local socket /run/techomato/core.sock · CLI: techomato help`} />
      <SettingRow icon={<Info24Regular />} title="About" sub={`Techomato Cloud ${__APP_VERSION__} · © Koushik Mallik`} />
      <TwoFactor me={me.data} refresh={me.refresh} />
      <Users me={me.data} />
      {me.data?.role === 'admin' && <AdminAccess />}
    </Page>
  )
}
