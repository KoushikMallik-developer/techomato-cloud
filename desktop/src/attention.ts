import { ago } from './time.ts'

export type Probe = { port: number; protocol: string; for: string; reachable: boolean | null }
export type Attention = { bad: boolean; text: string; page: string; action: string }

/** What a home-server owner must act on: failed deploys, ports or domains the internet can't reach, backups at risk.
 *  A port blocked over IPv4 but open over IPv6 is fine (CGNAT), so only ports closed on every tested family count. */
export function attention(apps: any[] | undefined, outside: { ports?: Probe[]; ports6?: Probe[] } | null | undefined, domains: any[] | undefined, backup: any, now: number, alerts: { ts: number; level: string; title: string; message: string }[] = [], securityUpdates = 0): Attention[] {
  const out: Attention[] = []
  // an error alert of the last day still counts until a later alert about the same task follows it ("shop is back up" after "shop is down")
  const task = (title: string) => title.replace(/ (is down|is back up|failed)$/, '')
  const latest = new Map<string, (typeof alerts)[number]>()
  for (const a of alerts) if (now - a.ts < 86400 && (latest.get(task(a.title))?.ts ?? 0) <= a.ts) latest.set(task(a.title), a)
  for (const a of latest.values()) if (a.level === 'error') out.push({ bad: true, text: `${a.title}: ${a.message}`, page: 'automation', action: 'Open Automation' })
  for (const a of apps ?? []) if (a.deploys?.at(-1)?.status === 'failed') out.push({ bad: true, text: `The last deploy of ${a.name} failed; the previous version keeps running`, page: `apps/${a.name}`, action: 'Open Apps' })
  const tested = [...outside?.ports ?? [], ...outside?.ports6 ?? []].filter(p => p.reachable !== null)
  const closed = [...new Set(tested.map(p => `${p.port}/${p.protocol}`))].filter(k => tested.filter(p => `${p.port}/${p.protocol}` === k).every(p => !p.reachable))
  if (closed.length) out.push({ bad: true, text: `Not reachable from the internet: ${closed.join(', ')}`, page: 'network/internet', action: 'Open Network' })
  const lost = (domains ?? []).filter(d => !d.points_here && !d.proxied).map(d => d.domain)
  if (lost.length) out.push({ bad: false, text: `DNS does not point here: ${lost.join(', ')}`, page: 'network/dns', action: 'Open Domains & DNS' })
  if (backup && !backup.repo) out.push({ bad: false, text: 'Backups are not set up', page: 'backups', action: 'Set up backups' })
  else if (backup?.last_result?.startsWith('Failed')) out.push({ bad: true, text: 'The last backup failed', page: 'backups', action: 'Open Backups' })
  else if (backup && !backup.running && now - (backup.last_run ?? 0) > 86400) out.push({ bad: false, text: backup.last_run ? `The last backup ran ${ago(backup.last_run)}` : 'No backup has run yet', page: 'backups', action: 'Open Backups' })
  if (securityUpdates > 0) out.push({ bad: false, text: `${securityUpdates} Ubuntu security update${securityUpdates === 1 ? ' is' : 's are'} waiting`, page: 'security', action: 'Open Security' })
  // problems before checks, so the most urgent row is always first
  return out.sort((a, b) => Number(b.bad) - Number(a.bad))
}
