import { invoke, isTauri } from '@tauri-apps/api/core'
import { useCallback, useEffect, useRef, useState } from 'react'

/** Calls Techomato Core. Inside the app this goes through the Unix socket; in a browser, through the Vite proxy. */
export async function api<T = any>(method: string, path: string, body?: unknown): Promise<T> {
  if (isTauri()) return invoke<T>('core', { method, path, body: body ?? null })
  const r = await fetch(path, {
    method,
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    body: body ? JSON.stringify(body) : undefined,
  })
  const text = await r.text()
  if (!r.ok) throw new Error(text || r.statusText)
  try { return JSON.parse(text) } catch { return text as T }
}

export const get = <T = any>(path: string) => api<T>('GET', path)
export const post = <T = any>(path: string, body?: unknown) => api<T>('POST', path, body)
export const del = <T = any>(path: string) => api<T>('DELETE', path)

export function openTerminal(kind: 'host' | 'container' | 'vm-console', target?: string, engine?: string) {
  if (!isTauri()) return Promise.reject(new Error('Terminals open from the desktop app only'))
  return invoke('open_terminal', { kind, target, engine })
}

/** Polls a GET endpoint. Keeps the last good data while a refresh fails. */
export function usePoll<T = any>(path: string | null, ms = 2000) {
  const [data, setData] = useState<T>()
  const [error, setError] = useState<string>()
  const [loading, setLoading] = useState(true)
  const alive = useRef(true)
  const refresh = useCallback(async () => {
    if (!path) return
    try {
      const d = await get<T>(path)
      if (alive.current) { setData(d); setError(undefined) }
    } catch (e) {
      if (alive.current) setError(String(e instanceof Error ? e.message : e))
    } finally {
      if (alive.current) setLoading(false)
    }
  }, [path])
  useEffect(() => {
    alive.current = true
    setLoading(true)
    refresh()
    const t = ms > 0 ? setInterval(refresh, ms) : undefined
    return () => { alive.current = false; clearInterval(t) }
  }, [refresh, ms])
  return { data, error, loading, refresh }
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
