import { Field, Select } from '@fluentui/react-components'
import { usePoll } from '../api'
import { Hint } from '../ui'

export type Reach = 'both' | 'ipv4' | 'ipv6'
export const REACH: Record<Reach, string> = { both: 'IPv4 and IPv6', ipv4: 'IPv4 only', ipv6: 'IPv6 only' }

type Conn = { nat?: string; public_ipv6?: string | null }

/** Why a choice cannot work from the internet with this connection, if it cannot. */
export const reachWarning = (reach: Reach, c?: Conn | null) => !c ? null
  : reach !== 'ipv6' && c.nat === 'cgnat' ? 'Over IPv4 this stays unreachable from the internet: your provider uses carrier-grade NAT.'
  : reach !== 'ipv4' && !c.public_ipv6 ? 'This server has no public IPv6 address, so nothing reaches it over IPv6 yet.' : null

/** What the warnings need. A page with several selects fetches it once and passes it in: the check is slow. */
export function useReachInfo(wanted = true) {
  const conn = usePoll<Conn>(wanted ? '/api/connectivity' : null, 0)
  const ipv6 = usePoll<{ containers: boolean }>(wanted ? '/api/ipv6' : null, 0)
  return { conn: conn.data, containers: ipv6.data?.containers }
}

/** The IPv4 / IPv6 choice of one service, with a warning when this connection cannot honour it. */
export default function ReachSelect({ value, onChange, label = 'Reachable over', info }: { value: Reach; onChange: (v: Reach) => void; label?: string; info?: ReturnType<typeof useReachInfo> }) {
  const own = useReachInfo(!info)
  const { conn, containers } = info ?? own
  const warning = reachWarning(value, conn)
    ?? (value !== 'ipv4' && containers === false ? 'IPv6 for containers is off: turn it on under Network → Internet & HTTPS, or databases and load balancers do not answer from the internet over IPv6.' : null)
  return (
    <div>
      <Field label={label}>
        <Select value={value} onChange={(_, d) => onChange(d.value as Reach)}>{Object.entries(REACH).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</Select>
      </Field>
      {warning && <Hint style={{ marginTop: 4 }}>{warning}</Hint>}
    </div>
  )
}

/** For services on every address (shares, remote desktop): where to reach them over IPv6. */
export function Ipv6Address() {
  const { data } = usePoll<{ ipv6: string | null }>('/api/dns', 0)
  return data?.ipv6 ? <Hint style={{ marginBottom: 8 }}>Over IPv6 use <code>{data.ipv6}</code> in place of the server's IPv4 address. From the internet, the router's IPv6 firewall and this server's firewall must allow the port.</Hint> : null
}
