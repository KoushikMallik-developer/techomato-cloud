import { Radio, RadioGroup, Text, tokens } from '@fluentui/react-components'
import { Color24Regular, Info24Regular, PlugConnected24Regular } from '@fluentui/react-icons'
import { useContext, type ReactNode } from 'react'
import { usePoll } from '../api'
import { ThemeMode, type Mode } from '../main'
import { Card, Page } from '../ui'

function Row({ icon, title, sub, children }: { icon: ReactNode; title: string; sub?: string; children?: ReactNode }) {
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

export default function Settings() {
  const { mode, setMode } = useContext(ThemeMode)
  const health = usePoll('/api/health', 5000)
  return (
    <Page title="Settings">
      <Row icon={<Color24Regular />} title="App theme" sub="Choose light, dark, or match Ubuntu">
        <RadioGroup layout="horizontal" value={mode} onChange={(_, d) => setMode(d.value as Mode)}>
          <Radio value="light" label="Light" /><Radio value="dark" label="Dark" /><Radio value="system" label="System" />
        </RadioGroup>
      </Row>
      <Row icon={<PlugConnected24Regular />} title="Techomato Core"
        sub={health.error ? `Not reachable — ${health.error}` : `Version ${health.data?.version ?? '…'} · connected over the local socket /run/techomato/core.sock`} />
      <Row icon={<Info24Regular />} title="About" sub="Techomato Cloud 0.1.0 · © Koushik Mallik" />
    </Page>
  )
}
