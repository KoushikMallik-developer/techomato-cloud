import { Badge, Text, tokens } from '@fluentui/react-components'
import { HardDrive20Regular, PlugConnected20Regular } from '@fluentui/react-icons'
import { bytes, pct, usePoll } from '../api'
import { Card, ErrorBar, Grid, Loading, Meter, Page, Section } from '../ui'

export default function Storage() {
  const { data, error, loading, refresh } = usePoll('/api/system/info', 10000)
  if (loading && !data) return <Page title="Storage & network"><Loading /></Page>
  return (
    <Page title="Storage & network">
      <ErrorBar error={error} onRetry={refresh} />
      <Section>Drives</Section>
      <Grid min={300}>
        {(data?.disks ?? []).map((d: any) => {
          const used = d.total - d.available
          return (
            <Card key={d.mount}>
              <div style={{ display: 'flex', gap: 12, alignItems: 'center', marginBottom: 10 }}>
                <HardDrive20Regular />
                <div style={{ flexGrow: 1, minWidth: 0 }}>
                  <Text weight="semibold" block truncate wrap={false}>{d.mount}</Text>
                  <Text size={200} style={{ color: tokens.colorNeutralForeground3 }}>{d.name} · {d.fs}</Text>
                </div>
                <Badge appearance="tint">{d.kind}</Badge>
              </div>
              <Meter value={pct(used, d.total)} />
              <Text size={200} block style={{ marginTop: 6 }}>{bytes(d.available)} free of {bytes(d.total)}</Text>
            </Card>
          )
        })}
      </Grid>
      <Section>Network interfaces</Section>
      <Grid min={300}>
        {(data?.networks ?? []).map((n: any) => (
          <Card key={n.name}>
            <div style={{ display: 'flex', gap: 12, alignItems: 'center', marginBottom: 8 }}>
              <PlugConnected20Regular />
              <Text weight="semibold" truncate wrap={false}>{n.name}</Text>
            </div>
            <Text size={200} block className="selectable">MAC {n.mac}</Text>
            {n.ips.map((ip: string) => <Text key={ip} size={200} block className="selectable">{ip}</Text>)}
            <Text size={200} block style={{ color: tokens.colorNeutralForeground3, marginTop: 6 }}>
              Received {bytes(n.rx_total)} · Sent {bytes(n.tx_total)}
            </Text>
          </Card>
        ))}
      </Grid>
    </Page>
  )
}
