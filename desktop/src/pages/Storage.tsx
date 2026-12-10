import { Badge, Button, Text, tokens } from '@fluentui/react-components'
import { Add20Regular, HardDrive20Regular, PlugConnected20Regular } from '@fluentui/react-icons'
import { bytes, pct, post, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Meter, Output, Page, Row, Section, StatusDot, promptAsk, useAction, Hint, locked } from '../ui'

function Disks() {
  const { data, refresh } = usePoll('/api/storage', 30000)
  const act = useAction()
  if (!data) return <Loading />
  const disks = (data.devices ?? []).filter((d: any) => d.type === 'disk')
  return (
    <>
      <Section>Physical disks</Section>
      <Grid min={300}>
        {disks.map((d: any) => {
          const sm = data.smart?.[d.path]
          return (
            <Card key={d.path}>
              <div style={{ display: 'flex', gap: 12, alignItems: 'center', marginBottom: 8 }}>
                <HardDrive20Regular style={{ flexShrink: 0 }} />
                <Text weight="semibold" style={{ flexGrow: 1 }}>{d.model?.trim() || d.name}</Text>
                <Badge appearance="outline" color="informative" style={{ flexShrink: 0 }}>{d.rota ? 'HDD' : 'SSD'}{d.tran ? ` · ${d.tran.toUpperCase()}` : ''}</Badge>
              </div>
              <Row k="Device" v={d.path} mono />
              <Row k="Size" v={bytes(d.size)} />
              <Row k="Health" v={sm ? <><StatusDot ok={sm.passed === true} />{sm.passed === true ? 'Passed' : sm.passed === false ? 'FAILING' : 'Unknown'}</> : 'SMART unavailable'} />
              {sm?.temperature != null && <Row k="Temperature" v={`${sm.temperature} °C`} />}
              {sm?.power_on_hours != null && <Row k="Powered on" v={`${sm.power_on_hours.toLocaleString()} h`} />}
            </Card>
          )
        })}
      </Grid>
      {!!data.volume_groups?.length && <>
        <Section>LVM volume groups</Section>
        <Grid min={300}>
          {data.volume_groups.map((vg: any) => (
            <Card key={vg.vg_name}>
              <div style={{ display: 'flex', alignItems: 'center', marginBottom: 8 }}>
                <Text weight="semibold" style={{ flexGrow: 1 }}>{vg.vg_name}</Text>
                <Button size="small" icon={<Add20Regular />} onClick={async () => {
                  const name = await promptAsk(`New volume name in ${vg.vg_name}`, '', 'Next')
                  const size = name && await promptAsk('Size (e.g. 20G)', '10G', 'Create')
                  if (name && size) act(`Created /srv/${name}`, () => post('/api/storage/lvs', { vg: vg.vg_name, name, size })).then(refresh)
                }}>New volume</Button>
              </div>
              <Meter value={pct(+vg.vg_size - +vg.vg_free, +vg.vg_size)} label={`${vg.vg_name} used`} />
              <Text size={200} block style={{ marginTop: 6 }}>{bytes(+vg.vg_free)} free of {bytes(+vg.vg_size)}</Text>
              {(data.logical_volumes ?? []).filter((lv: any) => lv.vg_name === vg.vg_name).map((lv: any) => (
                <div key={lv.lv_name} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0', borderTop: `1px solid ${tokens.colorNeutralStroke3}`, marginTop: 6 }}>
                  <Text style={{ flexGrow: 1 }}>{lv.lv_name} <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{bytes(+lv.lv_size)}</Text></Text>
                  <Button disabled={locked()} size="small" appearance="subtle" onClick={async () => {
                    const size = await promptAsk(`New size for ${lv.lv_name} (grows the filesystem too)`, '', 'Resize')
                    if (size) act('Volume resized', () => post(`/api/storage/lvs/${vg.vg_name}/${lv.lv_name}/resize`, { size })).then(refresh)
                  }}>Resize</Button>
                  <Button disabled={locked()} size="small" appearance="subtle" onClick={() => act('Snapshot taken', () => post(`/api/storage/lvs/${vg.vg_name}/${lv.lv_name}/snapshot`, { size: '5G' })).then(refresh)}>Snapshot</Button>
                </div>
              ))}
            </Card>
          ))}
        </Grid>
      </>}
      {data.raid && <><Section>Software RAID</Section><Output height="auto">{data.raid}</Output></>}
    </>
  )
}

export default function Storage() {
  const { data, error, loading, refresh } = usePoll('/api/system/info', 10000)
  if (loading && !data) return <Page title="Server storage"><Loading /></Page>
  return (
    <Page title="Server storage">
      <ErrorBar error={error} onRetry={refresh} />
      <Section>Drives</Section>
      <Grid min={300}>
        {(data?.disks ?? []).map((d: any) => {
          const used = d.total - d.available
          return (
            <Card key={d.mount}>
              <div style={{ display: 'flex', gap: 12, alignItems: 'center', marginBottom: 10 }}>
                <HardDrive20Regular style={{ flexShrink: 0 }} />
                <div style={{ flexGrow: 1, minWidth: 0 }}>
                  <Text weight="semibold" block truncate wrap={false}>{d.mount}</Text>
                  <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{d.name} · {d.fs}</Text>
                </div>
                {!d.kind.startsWith('Unknown') && <Badge appearance="outline" color="informative" style={{ flexShrink: 0 }}>{d.kind}</Badge>}
              </div>
              <Meter value={pct(used, d.total)} label={`${d.mount} used`} />
              <Text size={200} block style={{ marginTop: 6 }}>{bytes(d.available)} free of {bytes(d.total)}</Text>
            </Card>
          )
        })}
      </Grid>
      <Disks />
      <Section>Network interfaces</Section>
      <Grid min={300}>
        {(data?.networks ?? []).map((n: any) => (
          <Card key={n.name}>
            <div style={{ display: 'flex', gap: 12, alignItems: 'center', marginBottom: 8 }}>
              <PlugConnected20Regular style={{ flexShrink: 0 }} />
              <Text weight="semibold" truncate wrap={false}>{n.name}</Text>
            </div>
            <Text size={200} block className="selectable">MAC {n.mac}</Text>
            {n.ips.map((ip: string) => <Text key={ip} size={200} block className="selectable">{ip}</Text>)}
            <Hint style={{ marginTop: 6 }}>
              Received {bytes(n.rx_total)} · Sent {bytes(n.tx_total)}
            </Hint>
          </Card>
        ))}
      </Grid>
    </Page>
  )
}
