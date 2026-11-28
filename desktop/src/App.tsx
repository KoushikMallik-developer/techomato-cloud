import {
  Dialog, DialogSurface, Input, Text, Toaster, Tooltip, makeStyles, mergeClasses, tokens,
} from '@fluentui/react-components'
import {
  AppsListDetail24Regular, BoxMultiple24Regular, DesktopPulse24Regular, DocumentText24Regular, Home24Regular,
  Search20Regular, Server24Regular, Settings24Regular, WindowConsole20Regular, DataUsage24Regular,
} from '@fluentui/react-icons'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useEffect, useMemo, useState, type ReactElement } from 'react'
import { openTerminal, usePoll } from './api'
import { TOASTER, useAction } from './ui'
import Containers from './pages/Containers'
import Dashboard from './pages/Dashboard'
import Logs from './pages/Logs'
import Monitor from './pages/Monitor'
import Services from './pages/Services'
import Settings from './pages/Settings'
import Storage from './pages/Storage'
import VMs from './pages/VMs'

type PageDef = { id: string; label: string; icon: ReactElement; el: () => ReactElement; keywords?: string }
const PAGES: PageDef[] = [
  { id: 'home', label: 'Home', icon: <Home24Regular />, el: () => <Dashboard />, keywords: 'dashboard overview health' },
  { id: 'monitor', label: 'Monitor', icon: <DesktopPulse24Regular />, el: () => <Monitor />, keywords: 'processes cpu ram gpu performance' },
  { id: 'containers', label: 'Containers', icon: <BoxMultiple24Regular />, el: () => <Containers />, keywords: 'docker podman images volumes networks' },
  { id: 'vms', label: 'Virtual machines', icon: <Server24Regular />, el: () => <VMs />, keywords: 'kvm qemu libvirt vm iso snapshot' },
  { id: 'storage', label: 'Storage', icon: <DataUsage24Regular />, el: () => <Storage />, keywords: 'disks volumes network interfaces' },
  { id: 'services', label: 'Services', icon: <AppsListDetail24Regular />, el: () => <Services />, keywords: 'systemd units daemons' },
  { id: 'logs', label: 'Logs', icon: <DocumentText24Regular />, el: () => <Logs />, keywords: 'journal events errors' },
]
const SETTINGS: PageDef = { id: 'settings', label: 'Settings', icon: <Settings24Regular />, el: () => <Settings />, keywords: 'theme appearance about' }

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
  body: { display: 'grid', gridTemplateColumns: '280px 1fr', minHeight: 0 },
  nav: { display: 'flex', flexDirection: 'column', padding: '4px 8px 12px', gap: '2px', overflowY: 'auto' },
  status: { display: 'flex', alignItems: 'center', gap: '12px', padding: '8px 12px 16px' },
  item: {
    position: 'relative', display: 'flex', alignItems: 'center', gap: '16px', height: '36px', padding: '0 12px',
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
  const [page, setPage] = useState(() => { try { return localStorage.getItem('page') || 'home' } catch { return 'home' } })
  const [palette, setPalette] = useState(false)
  const [query, setQuery] = useState('')
  const health = usePoll('/api/health', 5000)
  const act = useAction()

  const go = (id: string) => { setPage(id); setPalette(false); setQuery(''); try { localStorage.setItem('page', id) } catch { /* ignore */ } }

  const commands = useMemo(() => [
    ...[...PAGES, SETTINGS].map(p => ({ label: `Go to ${p.label}`, keywords: p.keywords ?? '', run: () => go(p.id), icon: p.icon })),
    { label: 'Open host terminal', keywords: 'shell bash console', run: () => { setPalette(false); act('Terminal opened', () => openTerminal('host')) }, icon: <WindowConsole20Regular /> },
  ], []) // eslint-disable-line react-hooks/exhaustive-deps
  const matches = commands.filter(c => `${c.label} ${c.keywords}`.toLowerCase().includes(query.toLowerCase()))

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'p')) { e.preventDefault(); setPalette(true) }
    }
    window.addEventListener('keydown', k)
    return () => window.removeEventListener('keydown', k)
  }, [])

  const current = [...PAGES, SETTINGS].find(p => p.id === page) ?? PAGES[0]
  const online = !!health.data && !health.error
  const navItem = (p: PageDef) => (
    <button key={p.id} className={mergeClasses(s.item, page === p.id && s.selected)} onClick={() => go(p.id)} aria-current={page === p.id ? 'page' : undefined}>
      {p.icon}{p.label}
    </button>
  )

  return (
    <div className={s.root}>
      <header className={s.titlebar} data-tauri-drag-region>
        <img src="/favicon.svg" width={16} height={16} alt="" data-tauri-drag-region />
        <Text className={s.appTitle} data-tauri-drag-region>Techomato Cloud</Text>
        <div className={s.search} data-tauri-drag-region>
          <Input className={s.searchBox} contentBefore={<Search20Regular />} placeholder="Search  (Ctrl+K)" readOnly onClick={() => setPalette(true)} onFocus={e => { e.target.blur(); setPalette(true) }} />
        </div>
        <WindowControls />
      </header>

      <div className={s.body}>
        <nav className={s.nav} aria-label="Main">
          <div className={s.status}>
            <img src="/favicon.svg" width={40} height={40} alt="" />
            <div>
              <Text weight="semibold" block>Techomato Cloud</Text>
              <Tooltip content={health.error ?? 'Connected to Techomato Core'} relationship="description">
                <Text size={200} style={{ color: online ? tokens.colorPaletteGreenForeground1 : tokens.colorPaletteRedForeground1 }}>
                  {health.loading && !health.data ? 'Connecting…' : online ? `Core ${health.data.version} · online` : 'Core offline'}
                </Text>
              </Tooltip>
            </div>
          </div>
          {PAGES.map(navItem)}
          <div style={{ flexGrow: 1 }} />
          <button className={s.item} onClick={() => act('Terminal opened', () => openTerminal('host'))}><WindowConsole20Regular style={{ width: 24 }} />Terminal</button>
          {navItem(SETTINGS)}
        </nav>
        <main className={s.content} key={current.id}>{current.el()}</main>
      </div>

      <Dialog open={palette} onOpenChange={(_, d) => { setPalette(d.open); setQuery('') }}>
        <DialogSurface className={s.palette} aria-label="Command palette">
          <Input
            autoFocus appearance="underline" placeholder="Type a command or page…" value={query} style={{ width: '100%', marginBottom: 8 }}
            contentBefore={<Search20Regular />}
            onChange={(_, d) => setQuery(d.value)}
            onKeyDown={e => { if (e.key === 'Enter' && matches[0]) matches[0].run() }}
          />
          {matches.map(c => (
            <button key={c.label} className={mergeClasses(s.item, s.result)} onClick={c.run}>{c.icon}{c.label}</button>
          ))}
          {!matches.length && <Text style={{ padding: 12 }} block>No results</Text>}
        </DialogSurface>
      </Dialog>
      <Toaster toasterId={TOASTER} position="bottom-end" />
    </div>
  )
}
