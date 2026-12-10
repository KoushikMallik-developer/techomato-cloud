import {
  Badge, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, MessageBar, MessageBarBody,
  Switch, Text, tokens,
} from '@fluentui/react-components'
import { ArrowDownload20Regular, Delete20Regular } from '@fluentui/react-icons'
import { useEffect, useRef, useState } from 'react'
import { bytes, del, post, usePoll } from '../api'
import { Card, Output, Row, Section, confirmAsk, useAction, Hint, locked } from '../ui'

type Counters = { cpu_ns: number; vcpus: number; mem_kb: number; mem_used_kb: number; rd_bytes: number; wr_bytes: number; rx_bytes: number; tx_bytes: number }
export type Rates = { cpu: number; mem: number; memUsed: number; disk: number; net: number }

/** Live per-VM usage, computed from two consecutive counter samples. */
export function useVmRates() {
  const { data } = usePoll<{ ts: number; vms: Record<string, Counters> }>('/api/vms/stats', 3000)
  const prev = useRef<typeof data>(undefined)
  const [rates, setRates] = useState<Record<string, Rates>>({})
  useEffect(() => {
    const p = prev.current
    if (data && p && data.ts > p.ts) {
      const dt = (data.ts - p.ts) / 1000
      const r: Record<string, Rates> = {}
      for (const [n, c] of Object.entries(data.vms)) {
        const o = p.vms[n]
        if (!o) continue
        r[n] = {
          cpu: Math.min(100, ((c.cpu_ns - o.cpu_ns) / 1e9 / dt / Math.max(1, c.vcpus)) * 100),
          mem: c.mem_kb * 1024,
          memUsed: c.mem_used_kb * 1024,
          disk: (c.rd_bytes - o.rd_bytes + c.wr_bytes - o.wr_bytes) / dt,
          net: (c.rx_bytes - o.rx_bytes + c.tx_bytes - o.tx_bytes) / dt,
        }
      }
      setRates(r)
    }
    prev.current = data
  }, [data])
  return rates
}

export function IsoLibrary({ onChange }: { onChange?: () => void }) {
  const isos = usePoll('/api/vms/isos', 0)
  const status = usePoll('/api/vms/isos/status', 3000)
  const act = useAction()
  const [url, setUrl] = useState('')
  const was = useRef(false)
  useEffect(() => {
    if (was.current && !status.data?.downloading) { isos.refresh(); onChange?.() }
    was.current = !!status.data?.downloading
  }, [status.data?.downloading]) // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <>
      <Section>ISO & cloud image library</Section>
      <Card>
        <div style={{ display: 'flex', gap: 8, marginBottom: 8 }}>
          <Input aria-label="ISO download URL" value={url} onChange={(_, d) => setUrl(d.value)} style={{ flexGrow: 1 }} placeholder="https://releases.ubuntu.com/24.04/ubuntu-24.04-live-server-amd64.iso" />
          <Button appearance="primary" icon={<ArrowDownload20Regular />} disabled={locked() || (!url || status.data?.downloading)} onClick={async () => { if (await act('Download started', () => post('/api/vms/isos', { url }))) setUrl(''); status.refresh() }}>Download</Button>
        </div>
        {status.data?.downloading && <MessageBar intent="info" style={{ marginBottom: 8 }}><MessageBarBody>Downloading… new VMs can use it when it finishes.</MessageBarBody></MessageBar>}
        {(isos.data?.files ?? []).map((f: string) => (
          <div key={f} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '2px 0' }}>
            <Text font="monospace" style={{ flexGrow: 1 }}>{f}</Text>
            {/\.(qcow2|img|raw)$/.test(f) && <Badge color="informative" appearance="outline">cloud image</Badge>}
            <Button disabled={locked()} size="small" appearance="subtle" icon={<Delete20Regular />} aria-label={`Delete ${f}`} onClick={async () => { if (await confirmAsk(`Delete ${f}?`, 'VMs created from a cloud image still need it as their base disk.')) { await act('Deleted', () => del(`/api/vms/isos/${encodeURIComponent(f)}`)); isos.refresh() } }} />
          </div>
        ))}
        {!isos.data?.files?.length && <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>Nothing yet — download an installer ISO or a cloud image (.img / .qcow2).</Text>}
      </Card>
    </>
  )
}

export function GpuDialog({ vm, onClose }: { vm: string | null; onClose: () => void }) {
  const gpus = usePoll(vm ? '/api/vms/gpus' : null, 0)
  const act = useAction()
  const run = (a: string, device: string) => act(a === 'attach' ? 'Device attached — start the VM to use it' : 'Device detached', () => post(`/api/vms/${vm}/gpu/${a}`, { device }))
  return (
    <Dialog open={!!vm} onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 640 }}>
        <DialogBody>
          <DialogTitle>GPU passthrough · {vm}</DialogTitle>
          <DialogContent>
            {gpus.data && !gpus.data.iommu && <MessageBar intent="warning" style={{ marginBottom: 8 }}><MessageBarBody>IOMMU is off. Enable VT-d / AMD-Vi in the BIOS and add intel_iommu=on (or amd_iommu=on) iommu=pt to the kernel command line, then reboot.</MessageBarBody></MessageBar>}
            <Hint style={{ marginBottom: 8 }}>The device is given to the VM exclusively while it runs. Pass the GPU's audio function too. The host can't use a GPU that a running VM owns.</Hint>
            {(gpus.data?.devices ?? []).map((g: any) => (
              <Card key={g.id} style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 4 }}>
                <div style={{ flexGrow: 1 }}>
                  <Text block>{g.product ?? g.id}</Text>
                  <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{g.vendor} · {g.class} · {g.id} · IOMMU group {g.iommu_group ?? '—'} · driver {g.driver ?? '—'}</Text>
                </div>
                <Button size="small" onClick={() => run('attach', g.id)}>Attach</Button>
                <Button size="small" onClick={() => run('detach', g.id)}>Detach</Button>
              </Card>
            ))}
            {gpus.data && !gpus.data.devices.length && <Text>No GPUs found.</Text>}
          </DialogContent>
          <DialogActions><Button onClick={onClose}>Close</Button></DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export function MigrateDialog({ vm, onClose }: { vm: string | null; onClose: () => void }) {
  const status = usePoll(vm ? `/api/vms/${vm}/migrate` : null, 3000)
  const act = useAction()
  const [host, setHost] = useState('')
  const [live, setLive] = useState(true)
  return (
    <Dialog open={!!vm} onOpenChange={(_, d) => !d.open && onClose()}>
      <DialogSurface style={{ maxWidth: 640 }}>
        <DialogBody>
          <DialogTitle>Move {vm} to another server</DialogTitle>
          <DialogContent style={{ display: 'grid', gap: 12 }}>
            <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>The other server needs libvirt (install Techomato Cloud there) and must accept SSH from this server's root account. Disks are copied, so this takes a while.</Text>
            <Field label="Destination"><Input value={host} onChange={(_, d) => setHost(d.value)} placeholder="root@10.0.0.20" /></Field>
            <Switch label="Live (keep the VM running while it moves)" checked={live} onChange={(_, d) => setLive(d.checked)} />
            {status.data?.log && <><Row k="Status" v={status.data.running ? 'moving…' : 'finished'} /><Output height="30vh">{status.data.log}</Output></>}
          </DialogContent>
          <DialogActions>
            <Button onClick={onClose}>Close</Button>
            <Button appearance="primary" disabled={locked() || (!host || status.data?.running)} onClick={async () => { await act('Migration started', () => post(`/api/vms/${vm}/migrate`, { host, live })); status.refresh() }}>Move</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

export const fmtRate = (r?: Rates) => (r ? `${r.cpu.toFixed(0)}% CPU · ${bytes(r.memUsed || r.mem)} · disk ${bytes(r.disk)}/s · net ${bytes(r.net)}/s` : '—')
