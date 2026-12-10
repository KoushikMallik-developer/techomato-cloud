import {
  Button, CounterBadge, Dialog, DialogSurface, Input, Popover, PopoverSurface, PopoverTrigger, Text, Toaster, Tooltip, makeStyles, mergeClasses, tokens,
} from '@fluentui/react-components'
import {
  Alert20Regular, AppsListDetail24Regular, BoxMultiple24Regular, CloudArrowUp24Regular, Database24Regular, DesktopPulse24Regular,
  DocumentText24Regular, Flash24Regular, Globe24Regular, Home24Regular, Rocket24Regular, Search20Regular, Server24Regular,
  Settings24Regular, WindowConsole20Regular, BookQuestionMark24Regular, DataUsage24Regular, Folder24Regular, ShieldLock24Regular, Wrench24Regular, ArrowSplit24Regular, Grid24Regular, CloudOff20Regular, ChevronDown16Regular, ChevronRight16Regular, FolderLink24Regular, Archive24Regular,
} from '@fluentui/react-icons'
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Suspense, lazy, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactElement } from 'react'
import { get, openTerminal, useOnline, usePoll } from './api'
import { DialogHost, Loading, Locked, StatusDot, TOASTER, ago, exact, useAction } from './ui'

// the same width at which the nav pane drops its labels (see styles.label)
const COMPACT = '(max-width: 800px)'
const watchCompact = (cb: () => void) => { const m = matchMedia(COMPACT); m.addEventListener('change', cb); return () => m.removeEventListener('change', cb) }
const useCompact = () => useSyncExternalStore(watchCompact, () => matchMedia(COMPACT).matches)
// Pages load on first visit, so start-up only parses the shell.
const Apps = lazy(() => import('./pages/Apps'))
const Automation = lazy(() => import('./pages/Automation'))
const Backups = lazy(() => import('./pages/Backups'))
const Databases = lazy(() => import('./pages/Databases'))
const Network = lazy(() => import('./pages/Network'))
const Balancers = lazy(() => import('./pages/Balancers'))
const Security = lazy(() => import('./pages/Security'))
const Containers = lazy(() => import('./pages/Containers'))
const Catalog = lazy(() => import('./pages/Catalog'))
const Dashboard = lazy(() => import('./pages/Dashboard'))
const Docs = lazy(() => import('./pages/Docs'))
const Files = lazy(() => import('./pages/Files'))
const System = lazy(() => import('./pages/System'))
const Logs = lazy(() => import('./pages/Logs'))
const Monitor = lazy(() => import('./pages/Monitor'))
const Services = lazy(() => import('./pages/Services'))
const Settings = lazy(() => import('./pages/Settings'))
const Storage = lazy(() => import('./pages/Storage'))
const Shares = lazy(() => import('./pages/Shares').then(m => ({ default: m.Shares })))
const ObjectStorage = lazy(() => import('./pages/Shares').then(m => ({ default: m.ObjectStorage })))
const VMs = lazy(() => import('./pages/VMs'))

type PageDef = { id: string; label: string; icon: ReactElement; el: () => ReactElement; keywords?: string }
const PAGES: PageDef[] = [
  { id: 'home', label: 'Home', icon: <Home24Regular />, el: () => <Dashboard />, keywords: 'dashboard overview health' },
  { id: 'monitor', label: 'Monitor', icon: <DesktopPulse24Regular />, el: () => <Monitor />, keywords: 'processes cpu ram gpu performance' },
  { id: 'apps', label: 'Apps', icon: <Rocket24Regular />, el: () => <Apps />, keywords: 'deploy git hosting paas render domains' },
  { id: 'catalog', label: 'App catalog', icon: <Grid24Regular />, el: () => <Catalog />, keywords: 'one-click install self-hosted nextcloud jellyfin media gitea git vaultwarden bitwarden password syncthing home assistant n8n' },
  { id: 'databases', label: 'Databases', icon: <Database24Regular />, el: () => <Databases />, keywords: 'postgres mysql mariadb mongo redis' },
  { id: 'containers', label: 'Containers', icon: <BoxMultiple24Regular />, el: () => <Containers />, keywords: 'docker podman images volumes networks' },
  { id: 'vms', label: 'Virtual machines', icon: <Server24Regular />, el: () => <VMs />, keywords: 'kvm qemu libvirt vm iso snapshot' },
  { id: 'storage', label: 'Server storage', icon: <DataUsage24Regular />, el: () => <Storage />, keywords: 'disks drives volumes lvm raid smart network interfaces' },
  { id: 'shares', label: 'File shares', icon: <FolderLink24Regular />, el: () => <Shares />, keywords: 'nfs smb samba windows macos network folder share' },
  { id: 's3', label: 'Object storage', icon: <Archive24Regular />, el: () => <ObjectStorage />, keywords: 's3 object buckets access keys garage' },
  { id: 'files', label: 'Files', icon: <Folder24Regular />, el: () => <Files />, keywords: 'file manager browse edit upload folders' },
  { id: 'network', label: 'Network', icon: <Globe24Regular />, el: () => <Network />, keywords: 'domains https firewall vpn wireguard rdp remote desktop cloudflare' },
  { id: 'lb', label: 'Load balancers', icon: <ArrowSplit24Regular />, el: () => <Balancers />, keywords: 'load balancer traffic backends health check failover sticky rate limit tcp' },
  { id: 'security', label: 'Security', icon: <ShieldLock24Regular />, el: () => <Security />, keywords: 'fail2ban brute force ban unban ssh vulnerability scan trivy cve ubuntu security updates' },
  { id: 'backups', label: 'Backups', icon: <CloudArrowUp24Regular />, el: () => <Backups />, keywords: 'restic restore snapshot disaster recovery' },
  { id: 'automation', label: 'Automation', icon: <Flash24Regular />, el: () => <Automation />, keywords: 'schedule tasks alerts cron webhook' },
  { id: 'services', label: 'Services', icon: <AppsListDetail24Regular />, el: () => <Services />, keywords: 'systemd units daemons' },
  { id: 'logs', label: 'Logs', icon: <DocumentText24Regular />, el: () => <Logs />, keywords: 'journal events errors' },
  { id: 'system', label: 'System', icon: <Wrench24Regular />, el: () => <System />, keywords: 'updates rollback repair security fail2ban ssh vulnerability scan trivy email smtp' },
]
// the menu, grouped so the 19 pages read as five areas
const GROUPS: [string, string[]][] = [
  ['Overview', ['home', 'monitor']],
  ['Workloads', ['apps', 'catalog', 'databases', 'containers', 'vms']],
  ['Storage', ['storage', 'shares', 's3', 'files', 'backups']],
  ['Network', ['network', 'lb', 'security']],
  ['Operations', ['automation', 'services', 'logs', 'system']],
]

// pages whose changes Core accepts from admins only (see admin_only in core/src/auth.rs)
const ADMIN_PAGES = new Set(['storage', 'shares', 's3', 'files', 'network', 'security', 'backups', 'services', 'system'])

const DOCS: PageDef = { id: 'docs', label: 'Help', icon: <BookQuestionMark24Regular />, el: () => <Docs />, keywords: 'help guide manual how to tutorial getting started' }
const SETTINGS: PageDef = { id: 'settings', label: 'Settings', icon: <Settings24Regular />, el: () => <Settings />, keywords: 'theme appearance about users mfa two-factor api keys groups' }

const useStyles = makeStyles({
  root: { display: 'grid', gridTemplateRows: '48px 1fr', height: '100%', color: tokens.colorNeutralForeground1 },
  titlebar: { display: 'flex', alignItems: 'center', gap: '12px', paddingLeft: '16px' },
  appTitle: { fontSize: '12px', flexShrink: 0 },
  search: { flexGrow: 1, display: 'flex', justifyContent: 'center' },
  searchBox: { width: 'min(460px, 50vw)' },
  controls: { display: 'flex', alignSelf: 'stretch' },
  ctl: {
    width: '46px', border: 'none', background: 'transparent', color: 'inherit', display: 'grid', placeItems: 'center', cursor: 'default',
    ':hover': { background: 'var(--subtle-hover)' },
  },
  close: { ':hover': { background: '#c42b1c', color: '#fff' } },
  body: { display: 'grid', gridTemplateColumns: '260px 1fr', minHeight: 0, '@media (max-width: 800px)': { gridTemplateColumns: '64px 1fr' } },
  label: { '@media (max-width: 800px)': { display: 'none' } },
  group: {
    display: 'flex', alignItems: 'center', justifyContent: 'space-between', height: '30px', flexShrink: 0, padding: '0 12px', border: 'none', borderRadius: '4px',
    background: 'transparent', font: 'inherit', fontSize: '12px', fontWeight: 600, color: tokens.colorNeutralForeground3, cursor: 'default',
    ':hover': { background: 'var(--subtle-hover)' }, ':focus-visible': { outline: `2px solid ${tokens.colorStrokeFocus2}` },
    '@media (max-width: 800px)': { height: '8px', padding: 0, pointerEvents: 'none' },
  },
  logoDot: { display: 'none', position: 'absolute', right: '-2px', bottom: '0', '@media (max-width: 800px)': { display: 'flex' } },
  nav: { display: 'flex', flexDirection: 'column', padding: '4px 8px 8px', gap: '2px', overflowY: 'auto' },
  status: { display: 'flex', alignItems: 'center', gap: '12px', padding: '8px 12px 16px' },
  item: {
    position: 'relative', display: 'flex', alignItems: 'center', gap: '16px', height: '34px', flexShrink: 0, padding: '0 12px',
    border: 'none', borderRadius: '4px', background: 'transparent', color: 'inherit', font: 'inherit', fontSize: '14px', textAlign: 'left', cursor: 'default',
    ':hover': { background: 'var(--subtle-hover)' },
    ':focus-visible': { outline: `2px solid ${tokens.colorStrokeFocus2}` },
  },
  selected: {
    background: 'var(--subtle-selected)',
    '::before': { content: '""', position: 'absolute', left: 0, top: '9px', bottom: '9px', width: '3px', borderRadius: '2px', background: 'var(--accent)' },
  },
  content: {
    overflowY: 'auto', background: 'var(--layer)', borderTopLeftRadius: '8px',
    borderTop: '1px solid var(--card-stroke)', borderLeft: '1px solid var(--card-stroke)',
  },
  palette: { padding: '8px', width: '560px', maxWidth: '90vw' },
  result: { width: '100%' },
})

type AlertItem = { ts: number; level: string; title: string; message: string }
type Hit = { label: string; keywords: string; page: string }

/** Names of apps, databases, containers and VMs, fetched when the palette opens. */
async function resources(): Promise<Hit[]> {
  const grab = async (path: string, page: string, kind: string, name: (x: any) => string | undefined) => {
    try {
      const d = await get<any>(path)
      const list: any[] = Array.isArray(d) ? d : d.containers ?? []
      return list.map(name).filter(Boolean).map(n => ({ label: `${kind}: ${n}`, keywords: kind.toLowerCase(), page: `${page}/${encodeURIComponent(n!)}` }))
    } catch { return [] }
  }
  const all = await Promise.all([
    grab('/api/apps', 'apps', 'App', x => x.name),  // opens the app itself (#apps/<name>)
    grab('/api/databases', 'databases', 'Database', x => x.db?.name),
    grab('/api/containers', 'containers', 'Container', x => x.Names),
    grab('/api/vms', 'vms', 'VM', x => x.name),
    grab('/api/lb', 'lb', 'Load balancer', x => x.name),
  ])
  return all.flat()
}

/** Bell with unread count; new Core alerts also become Ubuntu desktop notifications. */
function Notifications() {
  const s = useStyles()
  const [items, setItems] = useState<AlertItem[]>([])
  const [seen, setSeen] = useState(() => { try { return +(localStorage.getItem('alerts-seen') ?? 0) } catch { return 0 } })
  const last = useRef(Math.floor(Date.now() / 1000))
  useEffect(() => {
    const poll = async () => {
      try {
        const all = await get<AlertItem[]>('/api/alerts')
        setItems(all.slice().reverse())
        const fresh = all.filter(a => a.ts > last.current)
        if (fresh.length) {
          last.current = Math.max(...fresh.map(a => a.ts))
          if (isTauri() && (await isPermissionGranted() || (await requestPermission()) === 'granted')) {
            fresh.forEach(a => sendNotification({ title: a.title, body: a.message }))
          }
        }
      } catch { /* Core offline: the nav status shows it */ }
    }
    poll()
    const t = setInterval(poll, 10000)
    return () => clearInterval(t)
  }, [])
  const unread = items.filter(a => a.ts > seen).length
  const markRead = () => { const ts = items[0]?.ts ?? seen; setSeen(ts); try { localStorage.setItem('alerts-seen', String(ts)) } catch { /* ignore */ } }
  return (
    <Popover onOpenChange={(_, d) => d.open && markRead()} positioning="below-end">
      <PopoverTrigger>
        <button className={s.ctl} aria-label={`Notifications${unread ? `, ${unread} unread` : ''}`} style={{ position: 'relative' }}>
          <Alert20Regular />
          {!!unread && <CounterBadge count={unread} size="small" style={{ position: 'absolute', top: 8, right: 6 }} />}
        </button>
      </PopoverTrigger>
      <PopoverSurface style={{ width: 360, maxHeight: 480, overflowY: 'auto', padding: 12 }}>
        <Text weight="semibold" block style={{ marginBottom: 8 }}>Notifications</Text>
        {!items.length && <Text>You're all caught up.</Text>}
        {items.map((a, i) => (
          <div key={i} style={{ padding: '8px 0', borderTop: i ? `1px solid ${tokens.colorNeutralStroke3}` : undefined }}>
            <Text weight="semibold" block style={{ color: a.level === 'error' ? tokens.colorPaletteRedForeground1 : undefined }}>{a.title}</Text>
            <Text size={200} block>{a.message}</Text>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <Text size={200} title={exact(a.ts)} style={{ color: tokens.colorNeutralForeground3 }}>{ago(a.ts)}</Text>
              {/* every alert comes from an Automation task, except a failed alert email */}
              <Button size="small" appearance="transparent" onClick={() => { location.hash = a.title.startsWith('Email for') ? 'system' : 'automation' }}>
                {a.title.startsWith('Email for') ? 'Open Email alerts' : 'Open Automation'}
              </Button>
            </div>
          </div>
        ))}
      </PopoverSurface>
    </Popover>
  )
}

function WindowControls() {
  const s = useStyles()
  if (!isTauri()) return null
  const w = getCurrentWindow()
  const icon = (d: string) => <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1"><path d={d} /></svg>
  return (
    <div className={s.controls}>
      <button className={s.ctl} aria-label="Minimize" onClick={() => w.minimize()}>{icon('M0 5h10')}</button>
      <button className={s.ctl} aria-label="Maximize" onClick={() => w.toggleMaximize()}>{icon('M.5.5h9v9h-9z')}</button>
      <button className={mergeClasses(s.ctl, s.close)} aria-label="Close" onClick={() => w.close()}>{icon('M0 0l10 10M10 0L0 10')}</button>
    </div>
  )
}

export default function App() {
  const s = useStyles()
  const [page, setPage] = useState(() => { try { return location.hash.slice(1) || localStorage.getItem('page') || 'home' } catch { return 'home' } })
  const [palette, setPalette] = useState(false)
  // the palette opens from code, so return focus to where it was opened from when it closes
  const paletteFrom = useRef<HTMLElement | null>(null)
  const openPalette = () => {
    // Ctrl+K inside the open palette must not replace the place to return to
    if (!document.activeElement?.closest('[aria-label="Command palette"]')) paletteFrom.current = document.activeElement as HTMLElement | null
    setPalette(true)
  }
  const [query, setQuery] = useState('')
  const [sel, setSel] = useState(0)
  const health = usePoll('/api/health', 5000)
  const me = usePoll<{ user: string; role: string }>('/api/me', 60000).data
  const act = useAction()
  const online = useOnline()
  const [hits, setHits] = useState<Hit[]>([])
  useEffect(() => { if (palette) resources().then(setHits) }, [palette])

  // the popstate tells a page already open (Apps, Network) that its part of the address changed
  const go = (id: string) => { if (location.hash !== `#${id}`) { history.pushState(null, '', `#${id}`); dispatchEvent(new PopStateEvent('popstate')) } setPage(id); setPalette(false); setQuery(''); setSel(0); try { localStorage.setItem('page', id) } catch { /* ignore */ } }

  const commands = useMemo(() => [
    ...[...PAGES, DOCS, SETTINGS].map(p => ({ label: `Go to ${p.label}`, keywords: p.keywords ?? '', run: () => go(p.id), icon: p.icon })),
    { label: 'Open host terminal', keywords: 'shell bash console', run: () => { setPalette(false); act('Terminal opened', () => openTerminal('host')) }, icon: <WindowConsole20Regular /> },
  ], []) // eslint-disable-line react-hooks/exhaustive-deps
  const icons = Object.fromEntries([...PAGES, DOCS, SETTINGS].map(p => [p.id, p.icon]))
  const found = query ? hits.map(h => ({ label: h.label, keywords: h.keywords, run: () => go(h.page), icon: icons[h.page.split('/')[0]] })) : []
  const matches = [...commands, ...found].filter(c => `${c.label} ${c.keywords}`.toLowerCase().includes(query.toLowerCase())).slice(0, 12)

  useEffect(() => {
    const back = () => setPage(location.hash.slice(1) || 'home')
    window.addEventListener('popstate', back)
    return () => window.removeEventListener('popstate', back)
  }, [])

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); history[e.key === 'ArrowLeft' ? 'back' : 'forward']() }
      if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'p')) { e.preventDefault(); openPalette() }
    }
    window.addEventListener('keydown', k)
    return () => window.removeEventListener('keydown', k)
  }, [])

  const base = page.split('/')[0]
  // one group open at a time, so the menu always fits the window without scrolling; the page you are on keeps its group open
  const homeGroup = GROUPS.find(([, ids]) => ids.includes(base))?.[0]
  const [picked, setPicked] = useState<string | null>(null)
  useEffect(() => setPicked(null), [base])
  const openGroup = picked ?? homeGroup
  const current = [...PAGES, DOCS, SETTINGS].find(p => p.id === base) ?? PAGES[0]
  const coreUp = !!health.data && !health.error
  const compact = useCompact()
  // icon-only buttons show their name on hover and on keyboard focus
  const named = (label: string, el: ReactElement) => compact ? <Tooltip key={label} content={label} relationship="label" positioning="after">{el}</Tooltip> : el
  const navItem = (p: PageDef) => named(p.label,
    <button key={p.id} className={mergeClasses(s.item, base === p.id && s.selected)} onClick={() => go(p.id)} aria-current={base === p.id ? 'page' : undefined} aria-label={p.label}>
      {p.icon}<span className={s.label}>{p.label}</span>
    </button>
  )

  return (
    <div className={s.root}>
      <header className={s.titlebar} data-tauri-drag-region>
        <img src="/favicon.svg" width={16} height={16} alt="" data-tauri-drag-region />
        <Text className={s.appTitle} data-tauri-drag-region>Techomato Cloud</Text>
        <div className={s.search} data-tauri-drag-region>
          <Input className={s.searchBox} contentBefore={<Search20Regular />} placeholder="Search  (Ctrl+K)" readOnly onClick={openPalette} aria-label="Search pages, apps and more (opens search, Ctrl+K)" aria-haspopup="dialog"
            onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openPalette() } }} />
        </div>
        {!online && (
          <Tooltip content="Techomato Core is not reachable. Pages show the last data they loaded; changes are not possible until it is back." relationship="description">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 12, color: tokens.colorStatusWarningForeground1 }}><CloudOff20Regular />Offline · showing saved data</span>
          </Tooltip>
        )}
        <Notifications />
        <WindowControls />
      </header>

      <div className={s.body}>
        <nav className={s.nav} aria-label="Main">
          <div className={s.status}>
            <span style={{ position: 'relative', display: 'flex' }}>
              <img src="/favicon.svg" width={40} height={40} alt="" />
              <span className={s.logoDot}><StatusDot ok={coreUp} bad={!coreUp && !health.loading} label={health.loading && !health.data ? 'Connecting…' : coreUp ? 'Core online' : 'Core offline'} /></span>
            </span>
            <div className={s.label}>
              <Text weight="semibold" block>Techomato Cloud</Text>
              <Tooltip content={health.error ?? 'Connected to Techomato Core'} relationship="description">
                <Text size={200} style={{ color: coreUp ? tokens.colorPaletteGreenForeground1 : tokens.colorPaletteRedForeground1 }}>
                  {health.loading && !health.data ? 'Connecting…' : coreUp ? `Core ${health.data.version} · online` : 'Core offline'}
                </Text>
              </Tooltip>
              {me && <Text size={200} block style={{ color: tokens.colorNeutralForeground3 }}>{me.user} · {me.role}</Text>}
            </div>
          </div>
          {GROUPS.map(([title, ids]) => (
            <div key={title} role="group" aria-label={title} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              <button className={s.group} style={title === homeGroup && openGroup !== title ? { color: tokens.colorNeutralForeground1 } : undefined} aria-expanded={openGroup === title} onClick={() => setPicked(openGroup === title ? '' : title)}>
                <span className={s.label}>{title}</span>
                <span className={s.label} style={{ display: 'flex' }}>{openGroup === title ? <ChevronDown16Regular /> : <ChevronRight16Regular />}</span>
              </button>
              {(openGroup === title || compact) && ids.map(id => navItem(PAGES.find(p => p.id === id)!))}
            </div>
          ))}
          <div style={{ flexGrow: 1 }} />
          {named('Terminal', <button className={s.item} aria-label="Terminal" onClick={() => act('Terminal opened', () => openTerminal('host'))}><WindowConsole20Regular style={{ width: 24 }} /><span className={s.label}>Terminal</span></button>)}
          {navItem(DOCS)}
          {navItem(SETTINGS)}
        </nav>
        <main className={s.content} key={current.id}>
          <Locked.Provider value={me?.role === 'viewer' && current.id !== 'docs' && current.id !== 'settings' ? 'viewer' : me?.role === 'operator' && ADMIN_PAGES.has(current.id) ? 'admin-only' : ''}>
            <Suspense fallback={<Loading />}>{current.el()}</Suspense>
          </Locked.Provider>
        </main>
      </div>

      <Dialog open={palette} onOpenChange={(_, d) => { setPalette(d.open); setQuery(''); setSel(0); if (!d.open) requestAnimationFrame(() => paletteFrom.current?.focus()) }}>
        <DialogSurface className={s.palette} aria-label="Command palette">
          <Input
            autoFocus appearance="underline" placeholder="Search pages, apps, databases, containers, VMs…" value={query} style={{ width: '100%', marginBottom: 8 }}
            contentBefore={<Search20Regular />}
            onChange={(_, d) => { setQuery(d.value); setSel(0) }}
            onKeyDown={e => {
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setSel(i => (i + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % Math.max(matches.length, 1)) }
              if (e.key === 'Enter') matches[sel]?.run()
            }}
            role="combobox" aria-expanded aria-controls="palette-results" aria-activedescendant={matches[sel] ? `palette-${sel}` : undefined}
          />
          <div id="palette-results" role="listbox" aria-label="Results">
            {matches.map((c, i) => (
              <button key={c.label} id={`palette-${i}`} role="option" aria-selected={i === sel} tabIndex={-1}
                className={mergeClasses(s.item, s.result, i === sel && s.selected)} onClick={c.run} onMouseMove={() => setSel(i)}>{c.icon}{c.label}</button>
            ))}
          </div>
          {!matches.length && <Text style={{ padding: 12 }} block>No results</Text>}
        </DialogSurface>
      </Dialog>
      <Toaster toasterId={TOASTER} position="bottom-end" />
      <DialogHost />
    </div>
  )
}
