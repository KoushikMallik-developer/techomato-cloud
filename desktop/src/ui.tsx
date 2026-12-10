import {
  Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Input, MessageBar, MessageBarBody, MessageBarTitle, Spinner, Text, Toast, ToastBody, ToastTitle, makeStyles, mergeClasses, tokens, useToastController, Field, Switch,
} from '@fluentui/react-components'
import { ArrowLeft16Regular } from '@fluentui/react-icons'
import qrcode from 'qrcode-generator'
import { createContext, use, useEffect, useState, type ReactNode } from 'react'

export const TOASTER = 'toaster'

/** What the signed-in role may not change on the current page. Core refuses such changes anyway;
 *  the UI says so up front and disables the main buttons instead of failing after a click. */
export const Locked = createContext<'' | 'viewer' | 'admin-only'>('')
/** For `disabled=`: true when the current page is read-only for this role. `use` may sit inside conditions. */
export const locked = () => !!use(Locked)

const useStyles = makeStyles({
  page: { padding: '28px 40px 40px', maxWidth: '1400px', animationName: 'page-in', animationDuration: '.25s', animationTimingFunction: 'cubic-bezier(.1,.9,.2,1)' },
  header: { display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: '12px', marginBottom: '20px', minHeight: '40px' },
  // the title keeps a readable width; the buttons wrap onto the next line instead of squeezing it
  title: { fontSize: '28px', lineHeight: '36px', fontWeight: 600, flexGrow: 1, minWidth: '200px' },
  card: {
    backgroundColor: 'var(--card)',
    border: `1px solid var(--card-stroke)`,
    borderRadius: '8px',
    padding: '16px 20px',
    boxShadow: '0 2px 4px rgba(0,0,0,.04)',
  },
  section: { fontSize: '14px', fontWeight: 600, margin: '24px 0 8px' },
  center: { display: 'flex', justifyContent: 'center', padding: '48px' },
  grid: { display: 'grid', gap: '8px' },
  danger: {
    backgroundColor: tokens.colorStatusDangerBackground3, color: '#fff',
    ':hover': { backgroundColor: tokens.colorStatusDangerBackground3Hover, color: '#fff' },
    ':hover:active': { backgroundColor: tokens.colorStatusDangerBackground3Pressed, color: '#fff' },
  },
  empty: { display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '8px', padding: '48px', color: tokens.colorNeutralForeground3, textAlign: 'center' },
})

/** `back`: a link above the title to the page this one belongs to, so navigation stays out of the action buttons. */
export function Page({ title, actions, back, children }: { title: string; actions?: ReactNode; back?: { label: string; onClick: () => void }; children: ReactNode }) {
  const s = useStyles()
  return (
    <div className={s.page}>
      {back && <Button appearance="transparent" size="small" icon={<ArrowLeft16Regular />} onClick={back.onClick} style={{ marginLeft: -8, marginBottom: -12, color: tokens.colorNeutralForeground2 }}>{back.label}</Button>}
      <div className={s.header}>
        <Text as="h1" className={s.title}>{title}</Text>
        {actions}
      </div>
      <ReadOnlyNote />
      {children}
    </div>
  )
}

function ReadOnlyNote() {
  const why = use(Locked)
  if (!why) return null
  return (
    <MessageBar intent="info" style={{ marginBottom: 12 }}>
      <MessageBarBody>{why === 'viewer'
        ? 'You are signed in as a viewer: you can look at everything, but only operators and admins can make changes.'
        : 'Only admins can change this page. As an operator you can look at it.'}</MessageBarBody>
    </MessageBar>
  )
}

/** The part of the address after the page, as in #apps/shop or #network/dns: Back, the search box and
 *  links from Home land on it. Setting it adds a history entry. */
export function useSubPage(): [string, (sub: string) => void] {
  const read = () => decodeURIComponent(location.hash.slice(1).split('/')[1] ?? '')
  const [sub, setSub] = useState(read)
  useEffect(() => { const back = () => setSub(read()); window.addEventListener('popstate', back); return () => window.removeEventListener('popstate', back) }, [])
  return [sub, (next: string) => {
    const base = location.hash.slice(1).split('/')[0]
    history.pushState(null, '', `#${base}${next ? `/${encodeURIComponent(next)}` : ''}`)
    setSub(next)
  }]
}

/** On #page/<name>, scrolls the row or card marked data-item=<name> into view once the list has loaded, and flashes it. */
export function useShowItem(loaded: boolean) {
  const [sub] = useSubPage()
  useEffect(() => {
    if (!sub || !loaded) return
    const el = document.querySelector<HTMLElement>(`[data-item="${CSS.escape(sub)}"]`)
    el?.scrollIntoView({ block: 'center' })
    el?.animate([{ boxShadow: 'inset 0 0 0 2px var(--accent)' }, { boxShadow: 'inset 0 0 0 2px transparent' }], { duration: 2000 })
  }, [sub, loaded])
}

/** `item`: the name #page/<name> addresses, so search results and links land on this card. */
export function Card({ children, className, style, item }: { children: ReactNode; className?: string; style?: React.CSSProperties; item?: string }) {
  return <div className={mergeClasses(useStyles().card, className)} style={style} data-item={item}>{children}</div>
}

export function Section({ children }: { children: ReactNode }) {
  return <Text as="h2" block className={useStyles().section}>{children}</Text>
}

export function Grid({ min = 240, children }: { min?: number; children: ReactNode }) {
  return <div className={useStyles().grid} style={{ gridTemplateColumns: `repeat(auto-fill, minmax(${min}px, 1fr))` }}>{children}</div>
}

export function Loading() {
  return <div className={useStyles().center}><Spinner /></div>
}

export function Empty({ icon, title, children }: { icon?: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className={useStyles().empty}>
      <span style={{ fontSize: 40 }}>{icon}</span>
      <Text weight="semibold" size={400}>{title}</Text>
      {children}
    </div>
  )
}

/** Shown when a tool (docker, virsh, …) is missing or Core is unreachable. */
export function ErrorBar({ error, onRetry }: { error?: string; onRetry?: () => void }) {
  if (!error) return null
  return (
    <MessageBar intent="error" style={{ marginBottom: 12 }}>
      <MessageBarBody>
        <MessageBarTitle>{/Cannot reach Techomato Core/.test(error) ? 'Techomato Core is not reachable'
          : /not allowed/.test(error) ? 'Not allowed for your role' : 'Could not load this information'}</MessageBarTitle>
        <span className="selectable">{error}</span>
      </MessageBarBody>
      {onRetry && <Button appearance="transparent" onClick={onRetry}>Retry</Button>}
    </MessageBar>
  )
}

/** Runs an action, toasting success or the error text. Returns whether it succeeded. */
export function useAction() {
  const { dispatchToast } = useToastController(TOASTER)
  return async (label: string, fn: () => Promise<unknown>) => {
    try {
      await fn()
      dispatchToast(<Toast><ToastTitle>{label}</ToastTitle></Toast>, { intent: 'success' })
      return true
    } catch (e) {
      dispatchToast(
        <Toast><ToastTitle>{label} failed</ToastTitle><ToastBody>{String(e instanceof Error ? e.message : e)}</ToastBody></Toast>,
        { intent: 'error', timeout: 8000 },
      )
      return false
    }
  }
}

/** Area chart for a 0..max series, drawn as SVG. With `label`, it also states its range in words,
 *  for screen readers and for eyes: a flat band alone can't tell 30% from 90%. */
export function Sparkline({ values, max, color = tokens.colorPaletteBlueBorderActive, height = 48, label, fmt = n => n.toFixed(0) }: { values: number[]; max?: number; color?: string; height?: number; label?: string; fmt?: (n: number) => string }) {
  const w = 300
  const top = max ?? Math.max(1, ...values)
  const n = Math.max(values.length - 1, 1)
  const pts = values.map((v, i) => `${(i / n) * w},${height - (Math.min(v, top) / top) * (height - 2) - 1}`)
  const range = values.length ? `lowest ${fmt(Math.min(...values))} · highest ${fmt(Math.max(...values))}` : 'no readings yet'
  const chart = (
    <svg viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" style={{ width: '100%', height, display: 'block' }}
      {...(label ? { role: 'img', 'aria-label': `${label}: ${range}` } : { 'aria-hidden': true })}>
      {values.length > 1 && <>
        <polygon points={`0,${height} ${pts.join(' ')} ${w},${height}`} fill={color} opacity={0.15} />
        <polyline points={pts.join(' ')} fill="none" stroke={color} strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
      </>}
    </svg>
  )
  return label ? <>{chart}<Hint style={{ marginTop: 4 }}>{range[0].toUpperCase() + range.slice(1)}</Hint></> : chart
}

/** Thin progress bar in Windows 11 style. */
export function Meter({ value, color, label }: { value: number; color?: string; label?: string }) {
  const c = color ?? (value > 90 ? tokens.colorPaletteRedForeground1 : value > 75 ? tokens.colorPaletteDarkOrangeBorderActive : tokens.colorPaletteBlueBorderActive)
  return (
    <div style={{ height: 4, borderRadius: 2, background: tokens.colorNeutralStroke2, overflow: 'hidden' }} role="meter" aria-label={label} aria-valuenow={Math.round(value)} aria-valuemin={0} aria-valuemax={100}>
      <div style={{ width: `${Math.min(100, Math.max(0, value))}%`, height: '100%', background: c, borderRadius: 2, transition: 'width .4s' }} />
    </div>
  )
}

// ---- Fluent replacements for window.confirm / window.prompt (WebKitGTK may not show native ones) ----

type Ask = { title: string; message?: string; input?: string; danger?: boolean; ok?: string; resolve: (v: string | null) => void }
let pushAsk: ((a: Ask) => void) | null = null

function ask(title: string, o: Omit<Ask, 'title' | 'resolve'> = {}) {
  return new Promise<string | null>(resolve => (pushAsk ? pushAsk({ title, ...o, resolve }) : resolve(null)))
}
// red only where something is lost or cut off; a reversible change gets the normal button, or red stops meaning anything
const LOSES = /^(Delete|Remove|Revoke|Stop|Force stop|Restore|Revert|Roll back|Reset|Disconnect|Disable|Close|Sign out|Uninstall|Overwrite|Discard)/
/** Resolves true when the user confirms. */
export const confirmAsk = async (title: string, message?: string, ok = 'Delete') => (await ask(title, { message, danger: LOSES.test(ok), ok })) !== null
/** Resolves the entered text, or null when cancelled. */
export const promptAsk = (title: string, initial = '', ok = 'OK') => ask(title, { input: initial, ok })

export function DialogHost() {
  const s = useStyles()
  const [a, setA] = useState<Ask | null>(null)
  const [value, setValue] = useState('')
  useEffect(() => { pushAsk = x => { setValue(x.input ?? ''); setA(x) }; return () => { pushAsk = null } }, [])
  const close = (v: string | null) => { a?.resolve(v); setA(null) }
  return (
    <Dialog open={!!a} onOpenChange={(_, d) => !d.open && close(null)}>
      <DialogSurface style={{ maxWidth: 460 }}>
        <DialogBody>
          <DialogTitle>{a?.title}</DialogTitle>
          <DialogContent>
            {a?.message && <Text block>{a.message}</Text>}
            {a?.input !== undefined && <Input autoFocus value={value} onChange={(_, d) => setValue(d.value)} style={{ width: '100%' }} onKeyDown={e => e.key === 'Enter' && value && close(value)} />}
          </DialogContent>
          <DialogActions>
            <Button onClick={() => close(null)}>Cancel</Button>
            <Button appearance="primary" className={a?.danger ? s.danger : undefined}
              disabled={a?.input !== undefined && !value} onClick={() => close(a?.input !== undefined ? value : '')}>{a?.ok ?? 'OK'}</Button>
          </DialogActions>
        </DialogBody>
      </DialogSurface>
    </Dialog>
  )
}

/** Read-only monospace output box (logs, configs). */
export function Output({ children, height = '60vh' }: { children: ReactNode; height?: string }) {
  return (
    <pre className="selectable" style={{ height, overflow: 'auto', margin: 0, padding: 12, borderRadius: 4, background: tokens.colorNeutralBackground3, fontSize: 12, fontFamily: tokens.fontFamilyMonospace, whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>
      {children}
    </pre>
  )
}

/** Who gets an alert email: the default recipients from System → Email alerts, or addresses of its own. */
export function Recipients({ value, onChange, fallback = 'System → Email alerts' }: { value: string; onChange: (v: string) => void; fallback?: string }) {
  const [own, setOwn] = useState(!!value)
  return (
    <>
      <Switch checked={!own} onChange={(_, d) => { setOwn(!d.checked); if (d.checked) onChange('') }} label={`Send to the default recipients (${fallback})`} />
      {own && <Field label="Send to" hint="Separate several addresses with commas"><Input value={value} onChange={(_, d) => onChange(d.value)} placeholder="team@example.com" /></Field>}
    </>
  )
}

/** Small grey help text under a card, field or table. */
export function Hint({ children, style }: { children: ReactNode; style?: React.CSSProperties }) {
  return <Text size={200} block style={{ color: tokens.colorNeutralForeground3, ...style }}>{children}</Text>
}

/** Number tile: a label, a big value, a line under it, and optionally a meter or a sparkline. */
export function Tile({ label, value, sub, series, max, meter, color }: { label: string; value: ReactNode; sub?: ReactNode; series?: number[]; max?: number; meter?: number; color?: string }) {
  return (
    <Card>
      <Text size={200} block style={{ color: tokens.colorNeutralForeground2 }}>{label}</Text>
      <Text size={600} weight="semibold" block style={{ margin: '4px 0 2px' }}>{value}</Text>
      <Hint style={{ minHeight: 16 }}>{sub}</Hint>
      {meter != null && <div style={{ marginTop: 10 }}><Meter value={meter} label={label} /></div>}
      {series && <div style={{ marginTop: 10 }}><Sparkline values={series} max={max} color={color} /></div>}
    </Card>
  )
}

/** Labelled key/value row used on detail cards. */
export function Row({ k, v, mono }: { k: string; v?: ReactNode; mono?: boolean }) {
  return (
    <div style={{ display: 'flex', justifyContent: 'space-between', gap: 16, padding: '6px 0', borderBottom: `1px solid ${tokens.colorNeutralStroke3}` }}>
      <Text style={{ color: tokens.colorNeutralForeground2, flexShrink: 0 }}>{k}</Text>
      <Text className="selectable" font={mono ? 'monospace' : undefined} style={{ textAlign: 'right', overflowWrap: 'anywhere' }}>{v ?? '—'}</Text>
    </div>
  )
}

/** Click handler props that also work from the keyboard (Enter / Space), for rows and list items. */
export const clickable = (fn: () => void) => ({
  role: 'button', tabIndex: 0, onClick: fn,
  onKeyDown: (e: React.KeyboardEvent) => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); fn() } },
})

export { ago, exact } from './time.ts'

/** Pass `label` when no text next to the dot says the same thing; otherwise it is hidden from screen readers. */
export function StatusDot({ ok, warn, bad, label }: { ok: boolean; warn?: boolean; bad?: boolean; label?: string }) {
  const c = ok ? tokens.colorPaletteGreenForeground1 : bad ? tokens.colorPaletteRedForeground1 : warn ? tokens.colorPaletteDarkOrangeBorderActive : tokens.colorNeutralForeground3
  return <span role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : true} title={label} style={{ display: 'inline-block', width: 8, height: 8, borderRadius: 4, background: c, marginRight: 8, flexShrink: 0 }} />
}

/** Drawn here, never by a web service: the text holds a private key. Black on white with a margin, so cameras read it in the dark theme too. */
export function QrCode({ text, label }: { text: string; label: string }) {
  const qr = qrcode(0, 'M')
  qr.addData(text)
  qr.make()
  const n = qr.getModuleCount()
  let d = ''
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (qr.isDark(y, x)) d += `M${x} ${y}h1v1h-1z`
  return (
    <svg role="img" aria-label={label} viewBox={`-4 -4 ${n + 8} ${n + 8}`} shapeRendering="crispEdges"
      style={{ display: 'block', width: 280, maxWidth: '100%', margin: '0 auto 12px', background: '#fff', flexShrink: 0 }}>
      <path d={d} fill="#000" />
    </svg>
  )
}
