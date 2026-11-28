import { FluentProvider, webDarkTheme, webLightTheme, type Theme } from '@fluentui/react-components'
import { StrictMode, createContext, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App.tsx'
import './index.css'

export type Mode = 'system' | 'light' | 'dark'
export const ThemeMode = createContext<{ mode: Mode; setMode: (m: Mode) => void }>({ mode: 'system', setMode: () => {} })

const load = (): Mode => { try { return (localStorage.getItem('theme') as Mode) || 'system' } catch { return 'system' } }
const dark = matchMedia('(prefers-color-scheme: dark)')

// Windows 11 surfaces: Mica window backdrop, layered cards, accent #0067c0 / #4cc2ff.
const surfaces = (isDark: boolean) => ({
  '--mica': isDark ? '#202020' : '#f3f3f3',
  '--card': isDark ? 'rgba(255,255,255,.05)' : 'rgba(255,255,255,.7)',
  '--card-stroke': isDark ? 'rgba(0,0,0,.25)' : 'rgba(0,0,0,.06)',
  '--layer': isDark ? 'rgba(58,58,58,.3)' : 'rgba(255,255,255,.5)',
  '--subtle-hover': isDark ? 'rgba(255,255,255,.06)' : 'rgba(0,0,0,.04)',
  '--subtle-selected': isDark ? 'rgba(255,255,255,.08)' : 'rgba(0,0,0,.06)',
  '--accent': isDark ? '#4cc2ff' : '#0067c0',
}) as React.CSSProperties

const brand = (t: Theme, isDark: boolean): Theme => ({
  ...t,
  colorBrandBackground: isDark ? '#4cc2ff' : '#0067c0',
  colorBrandBackgroundHover: isDark ? '#47b1e8' : '#1975c5',
  colorBrandBackgroundPressed: isDark ? '#42a1d2' : '#3183ca',
  colorNeutralForegroundOnBrand: isDark ? '#000' : '#fff',
  colorBrandForeground1: isDark ? '#4cc2ff' : '#0067c0',
  colorCompoundBrandStroke: isDark ? '#4cc2ff' : '#0067c0',
  colorCompoundBrandBackground: isDark ? '#4cc2ff' : '#0067c0',
  colorNeutralBackground1: isDark ? '#2b2b2b' : '#fbfbfb',
  borderRadiusMedium: '4px',
  fontFamilyBase: '"Segoe UI Variable Text", "Segoe UI", "Inter", "Ubuntu", system-ui, sans-serif',
})

function Root() {
  const [mode, setModeState] = useState<Mode>(load)
  const [sysDark, setSysDark] = useState(dark.matches)
  useEffect(() => {
    const f = (e: MediaQueryListEvent) => setSysDark(e.matches)
    dark.addEventListener('change', f)
    return () => dark.removeEventListener('change', f)
  }, [])
  const setMode = (m: Mode) => { setModeState(m); try { localStorage.setItem('theme', m) } catch { /* private mode */ } }
  const isDark = mode === 'dark' || (mode === 'system' && sysDark)
  return (
    <ThemeMode.Provider value={{ mode, setMode }}>
      <FluentProvider theme={brand(isDark ? webDarkTheme : webLightTheme, isDark)} style={{ height: '100%', background: 'var(--mica)', ...surfaces(isDark) }}>
        <App />
      </FluentProvider>
    </ThemeMode.Provider>
  )
}

createRoot(document.getElementById('root')!).render(<StrictMode><Root /></StrictMode>)
