import {
  Button, MessageBar, MessageBarBody, MessageBarTitle, Spinner, Text, Toast, ToastBody, ToastTitle,
  makeStyles, mergeClasses, tokens, useToastController,
} from '@fluentui/react-components'
import type { ReactNode } from 'react'

export const TOASTER = 'toaster'

const useStyles = makeStyles({
  page: { padding: '28px 40px 40px', maxWidth: '1400px', animationName: 'page-in', animationDuration: '.25s', animationTimingFunction: 'cubic-bezier(.1,.9,.2,1)' },
  header: { display: 'flex', alignItems: 'center', gap: '12px', marginBottom: '20px', minHeight: '40px' },
  title: { fontSize: '28px', lineHeight: '36px', fontWeight: 600, flexGrow: 1 },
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
export function Sparkline({ values, max, color = tokens.colorBrandForeground1, height = 48 }: { values: number[]; max?: number; color?: string; height?: number }) {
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
  const c = color ?? (value > 90 ? tokens.colorPaletteRedForeground1 : value > 75 ? tokens.colorPaletteMarigoldForeground1 : tokens.colorBrandForeground1)
  return (
    <div style={{ height: 4, borderRadius: 2, background: tokens.colorNeutralStroke2, overflow: 'hidden' }} role="meter" aria-valuenow={Math.round(value)} aria-valuemin={0} aria-valuemax={100}>
      <div style={{ width: `${Math.min(100, Math.max(0, value))}%`, height: '100%', background: c, borderRadius: 2, transition: 'width .4s' }} />
    </div>
  )
}

export function StatusDot({ ok, warn }: { ok: boolean; warn?: boolean }) {
  const c = ok ? tokens.colorPaletteGreenForeground1 : warn ? tokens.colorPaletteMarigoldForeground1 : tokens.colorNeutralForeground3
  return <span style={{ display: 'inline-block', width: 8, height: 8, borderRadius: 4, background: c, marginRight: 8, flexShrink: 0 }} />
}
