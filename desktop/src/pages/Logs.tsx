import { Button, Dropdown, Input, Option, Switch, Text, tokens } from '@fluentui/react-components'
import { ArrowClockwise20Regular, Search20Regular } from '@fluentui/react-icons'
import { useState } from 'react'
import { usePoll } from '../api'
import { Card, ErrorBar, Loading, Page } from '../ui'

type Entry = { ts: string; unit: string | null; priority: string; message: string | number[]; pid: string }

const LEVELS = ['Emergency', 'Alert', 'Critical', 'Error', 'Warning', 'Notice', 'Info', 'Debug']

const color = (p: number) =>
  p <= 3 ? tokens.colorPaletteRedForeground1 : p === 4 ? tokens.colorStatusWarningForeground1 : tokens.colorNeutralForeground1

// journald stores non-UTF-8 messages as byte arrays
const text = (m: Entry['message']) => (Array.isArray(m) ? new TextDecoder().decode(new Uint8Array(m)) : String(m ?? ''))

export default function Logs() {
  const [unit, setUnit] = useState('')
  const [grep, setGrep] = useState('')
  const [priority, setPriority] = useState('4')
  const [live, setLive] = useState(true)
  const params = new URLSearchParams({ lines: '500', priority })
  if (unit) params.set('unit', unit)
  if (grep) params.set('grep', grep)
  const { data, error, loading, refresh } = usePoll<Entry[]>(`/api/logs?${params}`, live ? 3000 : 0)

  return (
    <Page title="Logs">
      <div style={{ display: 'flex', gap: 8, marginBottom: 12, flexWrap: 'wrap', alignItems: 'center' }}>
        <Input aria-label="Service" placeholder="Service, e.g. docker.service" value={unit} onChange={(_, d) => setUnit(d.value)} />
        <Input aria-label="Search messages" contentBefore={<Search20Regular />} placeholder="Search messages" value={grep} onChange={(_, d) => setGrep(d.value)} />
        <Dropdown aria-label="Minimum level" value={`${LEVELS[+priority]} and above`} selectedOptions={[priority]} onOptionSelect={(_, d) => setPriority(d.optionValue!)}>
          {LEVELS.map((l, i) => <Option key={l} value={String(i)} text={`${l} and above`}>{l} and above</Option>)}
        </Dropdown>
        <Switch checked={live} onChange={(_, d) => setLive(d.checked)} label="Live" />
        <Button icon={<ArrowClockwise20Regular />} onClick={refresh}>Refresh</Button>
      </div>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : (
        <Card style={{ padding: 0 }}>
          <div className="selectable" style={{ maxHeight: 'calc(100vh - 230px)', overflow: 'auto', fontFamily: tokens.fontFamilyMonospace, fontSize: 12 }}>
            {[...(data ?? [])].reverse().map((e, i) => (
              <div key={i} style={{ display: 'grid', gridTemplateColumns: '190px 180px 1fr', gap: 12, padding: '3px 16px', borderBottom: `1px solid ${tokens.colorNeutralStroke3}`, color: color(+e.priority) }}>
                <Text font="monospace" size={200}>{new Date(+e.ts / 1000).toLocaleString()}</Text>
                <Text font="monospace" size={200} truncate wrap={false}>{e.unit}</Text>
                <Text font="monospace" size={200} style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>{+e.priority <= 4 && <strong>{LEVELS[+e.priority]}: </strong>}{text(e.message)}</Text>
              </div>
            ))}
            {!data?.length && <Text block style={{ padding: 16 }}>No entries match.</Text>}
          </div>
        </Card>
      )}
    </Page>
  )
}
