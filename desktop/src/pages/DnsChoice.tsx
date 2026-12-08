import { Field, MessageBar, MessageBarBody, Radio, RadioGroup, Switch, Text, tokens } from '@fluentui/react-components'
import { usePoll } from '../api'

// configured: Techomato keeps records; token: a Cloudflare token is saved
export type DnsInfo = { configured: boolean; token?: boolean; ipv4: string | null; ipv6: string | null; status: Record<string, string> }

// shortcut: assumes a two-part main domain (example.com); for example.co.uk it shows "app.example" instead of "app"
export const recordName = (domain: string) => domain.split('.').slice(0, -2).join('.') || '@'

/** The records an app's choice needs, mirroring dns::wanted in Core. */
export const wanted = (choice: string, v4?: string | null, v6?: string | null) =>
  choice === 'a' ? [{ type: 'A', value: v4, proxied: false }]
    : choice === 'aaaa' ? [{ type: 'AAAA', value: v6, proxied: true }]
      : choice === 'both' ? [{ type: 'A', value: v4, proxied: true }, { type: 'AAAA', value: v6, proxied: true }] : []

export const recordText = (domain: string, r: { type: string; value?: string | null; proxied: boolean }) =>
  `${r.type} · ${recordName(domain)} · ${r.value ?? (r.type === 'A' ? 'no public IPv4' : 'no public IPv6')} · ${r.proxied ? 'Proxied' : 'DNS only'}`

/** In the app form: which record points the app's domains at this server, and what to add (or that Techomato adds it). */
export default function DnsChoice({ domains, value, onChange }: { domains: string[]; value: string; onChange: (v: string) => void }) {
  const { data } = usePoll<DnsInfo>('/api/dns', 0)
  const records = wanted(value, data?.ipv4, data?.ipv6)
  return (
    <Field label="Point the domains at this server" hint="Pick the record your connection supports. Behind CGNAT (Jio, Airtel and most mobile networks) only IPv6 works.">
      <RadioGroup value={value} onChange={(_, d) => onChange(d.value)}>
        <Radio value="aaaa" label={`IPv6: AAAA record ${data?.ipv6 ?? ''}, proxied by Cloudflare (works behind CGNAT; visitors with only IPv4 reach you through Cloudflare)`} />
        <Radio value="a" label={`IPv4: A record ${data?.ipv4 ?? ''}, DNS only (needs a real public IP and ports 80 and 443 forwarded on the router)`} />
        <Radio value="both" label="Both A and AAAA, proxied by Cloudflare" />
        <Radio value="" label="I manage DNS myself (or use a Cloudflare Tunnel)" />
      </RadioGroup>
      {records.length > 0 && <MessageBar intent={data?.configured ? 'success' : 'info'} style={{ marginTop: 8 }}>
        <MessageBarBody>
          {data?.configured
            ? 'Techomato creates these records in Cloudflare when you save and keeps them pointing at this server when its address changes:'
            : `Add these records at your DNS provider (Type · Name · Value · Cloudflare proxy). ${data?.token ? 'Automatic updates are off under Network → Domains & DNS:' : 'Or add a Cloudflare API token under Network → Domains & DNS, and Techomato creates them and keeps them updated:'}`}
          <ul style={{ margin: '6px 0', paddingLeft: 20, fontFamily: tokens.fontFamilyMonospace }}>
            {domains.flatMap(d => records.map(r => <li key={d + r.type}>{d}: {recordText(d, r)}</li>))}
          </ul>
          {value !== 'a' && <Text block size={200}>
            Also: in Cloudflare set <b>SSL/TLS</b> to <b>Full</b>, and in your router's IPv6 firewall allow inbound TCP 80 and 443 to <code>{data?.ipv6 ?? 'this server'}</code>.
          </Text>}
          {value === 'a' && <Text block size={200}>Also: forward TCP 80 and 443 on your router to this server.</Text>}
        </MessageBarBody>
      </MessageBar>}
    </Field>
  )
}

/** The HTTPS and DNS switches of something that is VPN only. */
export function VpnSwitches({ https, onHttps, manual, onManual, required }: { required?: boolean; https: boolean; onHttps: (on: boolean) => void; manual: boolean; onManual: (manual: boolean) => void }) {
  const { data } = usePoll<DnsInfo>('/api/dns', 0)
  return <>
    <Switch checked={https} disabled={required ? https : !https && !data?.token} onChange={(_, d) => onHttps(d.checked)} label="HTTPS over the VPN, with a Let's Encrypt certificate proved through Cloudflare DNS" />
    {data && !data.token && <Text size={200}>HTTPS needs a Cloudflare API token under Network → Domains &amp; DNS. Automatic record updates can stay off.</Text>}
    {https && <Text size={200}>The domain must be in your Cloudflare account. Its name appears in public certificate logs; the service stays private.</Text>}
    {data?.configured && <Switch checked={!manual} onChange={(_, d) => onManual(!d.checked)} label="Create and update the DNS record automatically (off: you manage it yourself)" />}
  </>
}
