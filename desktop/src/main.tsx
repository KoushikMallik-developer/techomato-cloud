import { FluentProvider, createDarkTheme, createLightTheme, type BrandVariants, type Theme } from '@fluentui/react-components'
import { StrictMode, createContext, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App.tsx'
import './index.css'

export type Mode = 'system' | 'light' | 'dark'
export const ThemeMode = createContext<{ mode: Mode; setMode: (m: Mode) => void }>({ mode: 'system', setMode: () => {} })

const load = (): Mode => { try { return (localStorage.getItem('theme') as Mode) || 'system' } catch { return 'system' } }
const dark = matchMedia('(prefers-color-scheme: dark)')

// Techomato orange ramp around #c8381f (the logo colour) at step 80.
const ORANGE: BrandVariants = {
  10: '#060201', 20: '#2a0c06', 30: '#46140a', 40: '#5d190c', 50: '#741f0f', 60: '#8c2613', 70: '#a52d17', 80: '#c8381f',
  90: '#d44d33', 100: '#de6247', 110: '#e6775d', 120: '#ed8c74', 130: '#f3a18b', 140: '#f8b6a3', 150: '#fbcbbc', 160: '#fee0d5',
}
const LIGHT = createLightTheme(ORANGE)
// Light mode: the logo's #c8381f reads as danger red on buttons, so actions use a true orange.
// White text on #c2410c is 5.2:1; on hover and press it only gets darker.
const LIGHT_ACTION = { rest: '#c2410c', hover: '#a8380a', pressed: '#8f3009' }
const DARK = createDarkTheme(ORANGE)

// Windows 11 surfaces: Mica window backdrop, layered cards; accent is Techomato orange.
const surfaces = (isDark: boolean) => ({
  '--mica': isDark ? '#202020' : '#f3f3f3',
  '--card': isDark ? 'rgba(255,255,255,.05)' : 'rgba(255,255,255,.7)',
  '--card-stroke': isDark ? 'rgba(0,0,0,.25)' : 'rgba(0,0,0,.06)',
  '--layer': isDark ? 'rgba(58,58,58,.3)' : 'rgba(255,255,255,.5)',
  '--subtle-hover': isDark ? 'rgba(255,255,255,.06)' : 'rgba(0,0,0,.04)',
  '--subtle-selected': isDark ? 'rgba(255,255,255,.08)' : 'rgba(0,0,0,.06)',
  '--accent': isDark ? ORANGE[120] : LIGHT_ACTION.rest,
}) as React.CSSProperties

const brand = (t: Theme, isDark: boolean): Theme => ({
  ...t,
  // Windows 11 style: a light accent with dark text in dark mode, the full-strength accent with white text in light mode
  colorBrandBackground: isDark ? ORANGE[120] : LIGHT_ACTION.rest,
  colorBrandBackgroundHover: isDark ? ORANGE[110] : LIGHT_ACTION.hover,
  colorBrandBackgroundPressed: isDark ? ORANGE[100] : LIGHT_ACTION.pressed,
  colorNeutralForegroundOnBrand: isDark ? '#000' : '#fff',
  colorBrandForeground1: isDark ? ORANGE[120] : LIGHT_ACTION.rest,
  colorBrandForeground2: isDark ? t.colorBrandForeground2 : LIGHT_ACTION.hover,
  colorBrandForegroundLink: isDark ? t.colorBrandForegroundLink : LIGHT_ACTION.hover,
  colorCompoundBrandStroke: isDark ? ORANGE[120] : LIGHT_ACTION.rest,
  colorCompoundBrandBackground: isDark ? ORANGE[120] : LIGHT_ACTION.rest,
  colorCompoundBrandBackgroundHover: isDark ? t.colorCompoundBrandBackgroundHover : LIGHT_ACTION.hover,
  colorCompoundBrandBackgroundPressed: isDark ? t.colorCompoundBrandBackgroundPressed : LIGHT_ACTION.pressed,
  colorNeutralBackground1: isDark ? '#2b2b2b' : '#fbfbfb',
  borderRadiusMedium: '4px',
  fontFamilyMonospace: '"Cascadia Mono", "Ubuntu Mono", monospace',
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
      <FluentProvider theme={brand(isDark ? DARK : LIGHT, isDark)} style={{ height: '100%', background: 'var(--mica)', ...surfaces(isDark) }}>
        <App />
      </FluentProvider>
    </ThemeMode.Provider>
  )
}

createRoot(document.getElementById('root')!).render(<StrictMode><Root /></StrictMode>)
