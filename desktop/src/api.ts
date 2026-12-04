import { invoke, isTauri } from '@tauri-apps/api/core'
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { promptAsk } from './ui'

// ---- connection state (drives the "offline" badge) ----
let online = true
const listeners = new Set<() => void>()
function setOnline(v: boolean) {
  if (v === online) return
  online = v
  listeners.forEach(l => l())
}
export const useOnline = () => useSyncExternalStore(l => { listeners.add(l); return () => listeners.delete(l) }, () => online)

async function raw<T>(method: string, path: string, body?: unknown): Promise<T> {
  if (isTauri()) return invoke<T>('core', { method, path, body: body ?? null })
  let r: Response
  try {
    r = await fetch(path, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      body: body ? JSON.stringify(body) : undefined,
    })
  } catch (e) {
    throw new Error(`Cannot reach Techomato Core: ${e}`)
  }
  const text = await r.text()
  if (r.status === 502 || r.status === 504) throw new Error('Cannot reach Techomato Core')
  if (!r.ok) throw new Error(text || r.statusText)
  try { return JSON.parse(text) } catch { return text as T }
}

/** Calls Techomato Core. Inside the app this goes through the Unix socket; in a browser, through the Vite proxy.
 *  When two-factor is on, changes ask for an authenticator code once every 15 minutes. */
export async function api<T = any>(method: string, path: string, body?: unknown): Promise<T> {
  try {
    const r = await raw<T>(method, path, body)
    setOnline(true)
    return r
  } catch (e) {
    const msg = String(e instanceof Error ? e.message : e)
    if (msg.includes('Cannot reach Techomato Core')) setOnline(false)
    else setOnline(true)
    if (msg.includes('mfa_required')) {
      const code = await promptAsk('Enter the 6-digit code from your authenticator app', '', 'Verify')
      if (!code) throw new Error('Cancelled — a code is needed to make changes')
      await raw('POST', '/api/mfa/unlock', { code })
      return raw<T>(method, path, body)
    }
    throw e instanceof Error ? e : new Error(msg)
  }
}

export const get = <T = any>(path: string) => api<T>('GET', path)
export const post = <T = any>(path: string, body?: unknown) => api<T>('POST', path, body)
export const del = <T = any>(path: string) => api<T>('DELETE', path)

export function openTerminal(kind: 'host' | 'container' | 'vm-console', target?: string, engine?: string) {
  if (!isTauri()) return Promise.reject(new Error('Terminals open from the desktop app only'))
  return invoke('open_terminal', { kind, target, engine })
}

const cacheKey = (p: string) => `tc-cache:${p}`
function cached<T>(path: string | null): T | undefined {
  if (!path) return undefined
  try { const v = localStorage.getItem(cacheKey(path)); return v ? JSON.parse(v) : undefined } catch { return undefined }
}

/** Polls a GET endpoint. Keeps the last good data while a refresh fails, and remembers it across restarts
 *  so pages still show something (marked stale) when Core is unreachable. */
export function usePoll<T = any>(path: string | null, ms = 2000) {
  const [data, setData] = useState<T | undefined>(() => cached<T>(path))
  const [error, setError] = useState<string>()
  const [loading, setLoading] = useState(true)
  const [stale, setStale] = useState(false)
  const alive = useRef(true)
  // numbers requests: only the newest one's answer is shown, so a slow one for a page just left is dropped
  const latest = useRef(0)
  const pending = useRef(0) // when the newest request started; 0 once it has answered
  const refresh = useCallback(async () => {
    const n = ++latest.current
    pending.current = 0
    if (!path) return
    pending.current = Date.now()
    const current = () => alive.current && n === latest.current
    try {
      const d = await get<T>(path)
      if (current()) { setData(d); setError(undefined); setStale(false) }
      try {
        const s = JSON.stringify(d)
        if (s.length < 200_000) localStorage.setItem(cacheKey(path), s)
      } catch { /* storage full or unavailable */ }
    } catch (e) {
      if (current()) { setError(String(e instanceof Error ? e.message : e)); setStale(true) }
    } finally {
      if (current()) { pending.current = 0; setLoading(false) }
    }
  }, [path])
  useEffect(() => {
    alive.current = true
    setLoading(true)
    setData(cached<T>(path))
    refresh()
    // no second request while one is out, unless it has hung for a minute
    const t = ms > 0 ? setInterval(() => { if (Date.now() - pending.current > 60_000) refresh() }, ms) : undefined
    return () => { alive.current = false; clearInterval(t) }
  }, [refresh, ms, path])
  return { data, error, loading, refresh, stale }
}

export function bytes(n?: number | null, digits = 1) {
  if (n == null || isNaN(n)) return '—'
  const u = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']
  let i = 0
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++ }
  return `${n.toFixed(i ? digits : 0)} ${u[i]}`
}

export function duration(s?: number) {
  if (!s) return '—'
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60)
  return d ? `${d}d ${h}h ${m}m` : h ? `${h}h ${m}m` : `${m}m`
}

export const pct = (a?: number, b?: number) => (a != null && b ? (a / b) * 100 : 0)
