import {
  Badge, Button, Combobox, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Dropdown, Field, Input,
  Menu, MenuDivider, MenuItem, MenuList, MenuPopover, MenuTrigger, Option, Radio, RadioGroup, Switch, Table, TableBody,
  TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea, tokens,
} from '@fluentui/react-components'
import {
  Add20Regular, ArrowClockwise20Regular, ArrowReset20Regular, Camera20Regular, Copy20Regular, Delete20Regular, Desktop20Regular,
  MoreHorizontal20Regular, Play20Regular, Power20Regular, Server24Regular, Stop20Regular,
} from '@fluentui/react-icons'
import { useState } from 'react'
import { openTerminal, post, usePoll } from '../api'
import { GpuDialog, IsoLibrary, MigrateDialog, fmtRate, useVmRates } from './VMExtras'
import { Card, Empty, ErrorBar, Loading, Page, StatusDot, confirmAsk, promptAsk, useAction, locked, useShowItem } from '../ui'

type VM = Record<string, string> & { name: string; ips?: string[]; template?: boolean }
const vmPath = (n: string, rest: string) => `/api/vms/${encodeURIComponent(n)}/${rest}`

function CreateVM({ open, onClose }: { open: boolean; onClose: (ok: boolean) => void }) {
  const isos = usePoll(open ? '/api/vms/isos' : null, 0)
  const variants = usePoll<string[]>(open ? '/api/vms/os-variants' : null, 0)
  const act = useAction()
  const [f, setF] = useState({ name: '', vcpus: '2', memory: '4096', disk: '40', source: 'iso', iso: '', cloud_image: '', os_variant: '', uefi: true, ssh_key: '' })
  const [busy, setBusy] = useState(false)
  const files: string[] = isos.data?.files ?? []
  const set = (k: keyof typeof f) => (_: unknown, d: { value: string }) => setF({ ...f, [k]: d.value })
  const [variantQ, setVariantQ] = useState('')
  const variantList = (variants.data ?? []).filter(v => v.toLowerCase().includes(variantQ.toLowerCase())).slice(0, 50)

  const submit = async () => {
    setBusy(true)
    const ok = await act(`Created ${f.name}`, () => post('/api/vms', {
      name: f.name, vcpus: +f.vcpus, memory_mb: +f.memory, disk_gb: +f.disk, uefi: f.uefi,
      os_variant: f.os_variant.split(/[\s,]/)[0] || null,
      iso: f.source === 'iso' ? f.iso : null,
      cloud_image: f.source === 'cloud' ? f.cloud_image : null,
      ssh_key: f.source === 'cloud' ? f.ssh_key : null,
    }))
    setBusy(false)
    if (ok) onClose(true)
  }
  return (
    <Dialog open={open} onOpenChange={(_, d) => !d.open && onClose(false)}>
      <DialogSurface style={{ maxWidth: 600 }}>
        <DialogBody>
          <DialogTitle>New virtual machine</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Field label="Name" required><Input value={f.name} onChange={set('name')} /></Field>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr', gap: 12 }}>
              <Field label="vCPUs"><Input type="number" min={1} value={f.vcpus} onChange={set('vcpus')} /></Field>
              <Field label="Memory (MB)"><Input type="number" min={256} step={512} value={f.memory} onChange={set('memory')} /></Field>
              <Field label="Disk (GB)"><Input type="number" min={1} value={f.disk} onChange={set('disk')} /></Field>
            </div>
            <Field label="Install from">
              <RadioGroup layout="horizontal" value={f.source} onChange={(_, d) => setF({ ...f, source: d.value })}>
                <Radio value="iso" label="ISO installer" /><Radio value="cloud" label="Cloud image (cloud-init)" />
              </RadioGroup>
            </Field>
            {!files.length && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>No images yet. Copy .iso or .qcow2/.img files into {isos.data?.dir ?? '/var/lib/techomato/isos'}.</Text>}
            {f.source === 'iso' ? (
              <Field label="ISO image">
                <Dropdown placeholder="Choose an ISO" value={f.iso} selectedOptions={[f.iso]} onOptionSelect={(_, d) => setF({ ...f, iso: d.optionValue! })}>
                  {files.filter(x => x.toLowerCase().endsWith('.iso')).map(x => <Option key={x}>{x}</Option>)}
                </Dropdown>
              </Field>
            ) : (
              <>
                <Field label="Cloud image">
                  <Dropdown placeholder="Choose a .qcow2 or .img" value={f.cloud_image} selectedOptions={[f.cloud_image]} onOptionSelect={(_, d) => setF({ ...f, cloud_image: d.optionValue! })}>
                    {files.filter(x => /\.(qcow2|img)$/i.test(x)).map(x => <Option key={x}>{x}</Option>)}
                  </Dropdown>
                </Field>
                <Field label="SSH public key" hint="Injected for the default user via cloud-init">
                  <Textarea textarea={{ style: { fontFamily: tokens.fontFamilyMonospace } }} value={f.ssh_key} onChange={set('ssh_key')} placeholder="ssh-ed25519 AAAA…" />
                </Field>
              </>
            )}
            <Field label="Operating system" hint="Optional — tunes virtual hardware">
              <Combobox freeform placeholder="Detect automatically" value={variantQ} onChange={e => setVariantQ(e.target.value)}
                onOptionSelect={(_, d) => { setVariantQ(d.optionText ?? ''); setF({ ...f, os_variant: d.optionValue ?? '' }) }}>
                {variantList.map(v => <Option key={v} value={v}>{v}</Option>)}
              </Combobox>
            </Field>
            <Switch checked={f.uefi} onChange={(_, d) => setF({ ...f, uefi: d.checked })} label="UEFI firmware (off = legacy BIOS)" />
          </DialogContent>
          <DialogActions>
            <Button onClick={() => onClose(false)}>Cancel</Button>
            <Button appearance="primary" disabled={locked() || (!f.name || busy)} onClick={submit}>{busy ? 'Creating…' : 'Create'}</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

function Snapshots({ vm, onClose }: { vm: string | null; onClose: () => void }) {
  const { data, refresh } = usePoll<string[]>(vm ? vmPath(vm, 'snapshots') : null, 0)
  const act = useAction()
  const [name, setName] = useState('')
  const snap = async (s: string, a: string, label: string) => { await act(label, () => post(vmPath(vm!, `snapshots/${encodeURIComponent(s)}/${a}`))); refresh() }
  return (
    <Dialog open={!!vm} onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 520 }}>
        <DialogBody>
          <DialogTitle>Snapshots · {vm}</DialogTitle>
          <DialogContent>
            <div style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
              <Input aria-label="Snapshot name" placeholder="Snapshot name" value={name} onChange={(_, d) => setName(d.value)} style={{ flexGrow: 1 }} />
              <Button appearance="primary" disabled={locked() || (!name)} onClick={() => { snap(name, 'create', `Snapshot ${name} taken`); setName('') }}>Take snapshot</Button>
            </div>
            {!data?.length && <Text>No snapshots.</Text>}
            {data?.map(s => (
              <div key={s} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0' }}>
                <Camera20Regular /><Text style={{ flexGrow: 1 }}>{s}</Text>
                <Button disabled={locked()} size="small" icon={<ArrowReset20Regular />} onClick={async () => await confirmAsk(`Revert ${vm} to ${s}?`, 'The current state is lost.', 'Revert') && snap(s, 'revert', `Reverted to ${s}`)}>Revert</Button>
                <Button disabled={locked()} size="small" appearance="subtle" icon={<Delete20Regular />} aria-label="Delete snapshot" onClick={() => snap(s, 'delete', `Deleted ${s}`)} />
              </div>
            ))}
          </DialogContent>
          <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export default function VMs() {
  const { data, error, loading, refresh } = usePoll<VM[]>('/api/vms', 5000)
  useShowItem(!!data)
  const act = useAction()
  const [create, setCreate] = useState(false)
  const [snaps, setSnaps] = useState<string | null>(null)
  const [gpu, setGpu] = useState<string | null>(null)
  const [move, setMove] = useState<string | null>(null)
  const rates = useVmRates()
  const run = async (vm: VM, a: string, label: string) => { await act(label, () => post(vmPath(vm.name, a))); refresh() }
  const clone = async (vm: VM) => {
    const name = await promptAsk(`Name for the clone of ${vm.name}`, `${vm.name}-clone`, 'Clone')
    if (name) { await act(`Cloned to ${name}`, () => post(vmPath(vm.name, 'clone'), { name })); refresh() }
  }
  return (
    <Page title="Virtual machines" actions={<>
      <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      <Button disabled={locked()} appearance="primary" icon={<Add20Regular />} onClick={() => setCreate(true)}>New VM</Button>
    </>}>
      <ErrorBar error={error && `${error} — is libvirt installed? Run "sudo techomato-setup".`} onRetry={refresh} />
      {loading && !data ? <Loading /> : !data?.length && !error ? (
        <Card><Empty icon={<Server24Regular />} title="No virtual machines">Create one from an ISO or a cloud image.</Empty></Card>
      ) : !!data?.length && (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Virtual machines">
            <TableHeader><TableRow>
              <TableHeaderCell>Name</TableHeaderCell><TableHeaderCell>State</TableHeaderCell><TableHeaderCell>vCPUs</TableHeaderCell>
              <TableHeaderCell>Memory</TableHeaderCell><TableHeaderCell>Usage</TableHeaderCell><TableHeaderCell>IP address</TableHeaderCell><TableHeaderCell>Autostart</TableHeaderCell>
              <TableHeaderCell style={{ width: 140 }} />
            </TableRow></TableHeader>
            <TableBody>
              {data.map(vm => {
                const up = vm.state === 'running'
                const auto = vm.autostart === 'enable'
                return (
                  <TableRow key={vm.name} data-item={vm.name}>
                    <TableCell><StatusDot ok={up} warn={vm.state === 'paused'} /><Text weight="semibold">{vm.name}</Text>{vm.template && <Badge color="informative" appearance="outline" style={{ marginLeft: 6 }}>template</Badge>}</TableCell>
                    <TableCell>{vm.state}</TableCell>
                    <TableCell>{vm['cpu(s)']}</TableCell>
                    <TableCell>{vm.max_memory ? `${Math.round(parseInt(vm.max_memory) / 1024)} MB` : '—'}</TableCell>
                    <TableCell><Text size={200}>{up ? fmtRate(rates[vm.name]) : '—'}</Text></TableCell>
                    <TableCell>{vm.ips?.join(', ') || '—'}</TableCell>
                    <TableCell>{auto ? 'On' : 'Off'}</TableCell>
                    <TableCell>
                      {up
                        ? <Button disabled={locked()} appearance="subtle" icon={<Power20Regular />} title="Shut down" aria-label={`Shut down ${vm.name}`} onClick={async () => await confirmAsk(`Shut down ${vm.name}?`, 'What runs inside it stops answering until you start it again.', 'Shut down') && run(vm, 'shutdown', `Shutting down ${vm.name}`)} />
                        : <Button disabled={locked()} appearance="subtle" icon={<Play20Regular />} title="Start" aria-label={`Start ${vm.name}`} onClick={() => run(vm, 'start', `Started ${vm.name}`)} />}
                      <Button appearance="subtle" icon={<Desktop20Regular />} title="Console" aria-label={`Open the console of ${vm.name}`} onClick={() => act('Console opened', () => openTerminal('vm-console', vm.name))} />
                      <Menu>
                        <MenuTrigger><Button appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`More actions for ${vm.name}`} /></MenuTrigger>
                        <MenuPopover><MenuList>
                          <MenuItem icon={<ArrowClockwise20Regular />} disabled={locked() || (!up)} onClick={async () => await confirmAsk(`Restart ${vm.name}?`, 'What runs inside it is unreachable for a minute while it starts again.', 'Restart') && run(vm, 'reboot', `Rebooting ${vm.name}`)}>Restart</MenuItem>
                          <MenuItem icon={<Stop20Regular />} disabled={locked() || (!up)} onClick={async () => await confirmAsk(`Force stop ${vm.name}?`, 'Like pulling the power cord — unsaved data in the VM is lost.', 'Force stop') && run(vm, 'force-stop', `Stopped ${vm.name}`)}>Force stop</MenuItem>
                          <MenuItem icon={<Camera20Regular />} onClick={() => setSnaps(vm.name)}>Snapshots…</MenuItem>
                          <MenuItem icon={<Copy20Regular />} disabled={locked() || (up)} onClick={() => clone(vm)}>Clone…</MenuItem>
                          <MenuItem onClick={() => setGpu(vm.name)}>GPU passthrough…</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => setMove(vm.name)}>Move to another server…</MenuItem>
                          <MenuItem disabled={locked() || (up)} onClick={async () => { await act(vm.template ? 'No longer a template' : 'Marked as template', () => post(vmPath(vm.name, 'template'), { template: !vm.template })); refresh() }}>{vm.template ? 'Unmark template' : 'Mark as template'}</MenuItem>
                          <MenuItem disabled={locked()} onClick={() => run(vm, auto ? 'autostart-off' : 'autostart-on', `Autostart ${auto ? 'off' : 'on'}`)}>{auto ? 'Disable' : 'Enable'} autostart</MenuItem>
                          <MenuDivider />
                          <MenuItem disabled={locked()} icon={<Delete20Regular />} onClick={async () => await confirmAsk(`Delete ${vm.name}?`, 'The VM and all its disks are removed. This cannot be undone.') && run(vm, 'delete', `Deleted ${vm.name}`)}>Delete</MenuItem>
                        </MenuList></MenuPopover>
                      </Menu>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      <CreateVM open={create} onClose={ok => { setCreate(false); if (ok) refresh() }} />
      <Snapshots vm={snaps} onClose={() => setSnaps(null)} />
      <GpuDialog vm={gpu} onClose={() => setGpu(null)} />
      <MigrateDialog vm={move} onClose={() => { setMove(null); refresh() }} />
      <IsoLibrary />
    </Page>
  )
}
