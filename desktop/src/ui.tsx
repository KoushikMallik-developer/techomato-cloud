import {
  Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Input, MessageBar, MessageBarBody, MessageBarTitle, Spinner, Text, Toast, ToastBody, ToastTitle, makeStyles, mergeClasses, tokens, useToastController, Field, Switch,
} from '@fluentui/react-components'
import { useEffect, useState, type ReactNode } from 'react'

export const TOASTER = 'toaster'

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

export function Page({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  const s = useStyles()
  return (
    <div className={s.page}>
      <div className={s.header}>
        <Text as="h1" className={s.title}>{title}</Text>
        {actions}
      </div>
      {children}
    </div>
  )
}

export function Card({ children, className, style }: { children: ReactNode; className?: string; style?: React.CSSProperties }) {
  return <div className={mergeClasses(useStyles().card, className)} style={style}>{children}</div>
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
        <MessageBarTitle>Something went wrong</MessageBarTitle>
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

/** Area chart for a 0..max series, drawn as SVG. */
export function Sparkline({ values, max, color = tokens.colorPaletteBlueBorderActive, height = 48 }: { values: number[]; max?: number; color?: string; height?: number }) {
  const w = 300
  const top = max ?? Math.max(1, ...values)
  const n = Math.max(values.length - 1, 1)
  const pts = values.map((v, i) => `${(i / n) * w},${height - (Math.min(v, top) / top) * (height - 2) - 1}`)
  return (
    <svg viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" style={{ width: '100%', height, display: 'block' }} aria-hidden>
      {values.length > 1 && <>
        <polygon points={`0,${height} ${pts.join(' ')} ${w},${height}`} fill={color} opacity={0.15} />
        <polyline points={pts.join(' ')} fill="none" stroke={color} strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
      </>}
    </svg>
  )
}

/** Thin progress bar in Windows 11 style. */
export function Meter({ value, color }: { value: number; color?: string }) {
  const c = color ?? (value > 90 ? tokens.colorPaletteRedForeground1 : value > 75 ? tokens.colorPaletteDarkOrangeBorderActive : tokens.colorPaletteBlueBorderActive)
  return (
    <div style={{ height: 4, borderRadius: 2, background: tokens.colorNeutralStroke2, overflow: 'hidden' }} role="meter" aria-valuenow={Math.round(value)} aria-valuemin={0} aria-valuemax={100}>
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
/** Resolves true when the user confirms. */
export const confirmAsk = async (title: string, message?: string, ok = 'Delete') => (await ask(title, { message, danger: true, ok })) !== null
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
      {meter != null && <div style={{ marginTop: 10 }}><Meter value={meter} /></div>}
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

export const ago = (ts?: number) => {
  if (!ts) return 'never'
  const s = Date.now() / 1000 - ts
  return s < 60 ? 'just now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 86400 ? `${Math.floor(s / 3600)} h ago` : new Date(ts * 1000).toLocaleString()
}

/** Pass `label` when no text next to the dot says the same thing; otherwise it is hidden from screen readers. */
export function StatusDot({ ok, warn, bad, label }: { ok: boolean; warn?: boolean; bad?: boolean; label?: string }) {
  const c = ok ? tokens.colorPaletteGreenForeground1 : bad ? tokens.colorPaletteRedForeground1 : warn ? tokens.colorPaletteDarkOrangeBorderActive : tokens.colorNeutralForeground3
  return <span role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : true} title={label} style={{ display: 'inline-block', width: 8, height: 8, borderRadius: 4, background: c, marginRight: 8, flexShrink: 0 }} />
}
