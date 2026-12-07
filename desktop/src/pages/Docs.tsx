import { Button, Input, Text, makeStyles, mergeClasses, tokens } from '@fluentui/react-components'
import { ArrowRight20Regular, Search20Regular } from '@fluentui/react-icons'
import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { DOCS, type DocTopic } from '../docs'
import { Card, Empty, Page } from '../ui'

const SHOTS = import.meta.glob('../../../docs/images/guide/*.webp', { eager: true, query: '?url', import: 'default' }) as Record<string, string>
const shot = (name: string) => SHOTS[`../../../docs/images/guide/${name}.webp`]

const useStyles = makeStyles({
  layout: { display: 'grid', gridTemplateColumns: '240px 1fr', gap: '24px', alignItems: 'start', '@media (max-width: 1000px)': { gridTemplateColumns: '1fr' } },
  list: { display: 'flex', flexDirection: 'column', gap: '2px', '@media (max-width: 1000px)': { flexDirection: 'row', flexWrap: 'wrap' } },
  item: {
    textAlign: 'left', border: 'none', background: 'transparent', color: tokens.colorNeutralForeground1, font: 'inherit', cursor: 'pointer',
    padding: '8px 12px', borderRadius: tokens.borderRadiusMedium, minHeight: '36px',
    ':hover': { backgroundColor: tokens.colorSubtleBackgroundHover },
    ':focus-visible': { outline: `2px solid ${tokens.colorStrokeFocus2}`, outlineOffset: '-2px' },
  },
  selected: { backgroundColor: tokens.colorSubtleBackgroundSelected, fontWeight: 600 },
  article: { padding: '24px 28px', maxWidth: '860px', lineHeight: '1.6' },
  h2: { fontSize: '24px', lineHeight: '32px', fontWeight: 600, margin: '0 0 8px', ':focus': { outline: 'none' } },
  h3: { fontSize: '16px', fontWeight: 600, margin: '24px 0 6px' },
  summary: { fontSize: '15px', color: tokens.colorNeutralForeground2, margin: '0 0 12px' },
  ol: { margin: '6px 0', paddingLeft: '24px', '& li': { marginBottom: '6px' } },
  shot: { display: 'block', width: '100%', height: 'auto', margin: '8px 0 12px', borderRadius: tokens.borderRadiusMedium, border: `1px solid ${tokens.colorNeutralStroke2}` },
  body: { overflowWrap: 'anywhere', '& code': { fontFamily: tokens.fontFamilyMonospace, fontSize: '0.92em', backgroundColor: tokens.colorNeutralBackground3, padding: '1px 4px', borderRadius: tokens.borderRadiusSmall } },
})

const PAGE_NAME: Record<string, string> = {
  home: 'Home', monitor: 'Monitor', apps: 'Apps', catalog: 'App catalog', databases: 'Databases', containers: 'Containers', vms: 'Virtual machines',
  lb: 'Load balancers', security: 'Security', storage: 'Server storage', shares: 'File shares', s3: 'Object storage', files: 'Files', network: 'Network', backups: 'Backups', automation: 'Automation', services: 'Services', logs: 'Logs', system: 'System', settings: 'Settings',
}

// **bold** marks the names of buttons and fields as they appear in the app, `code` what you type
const rich = (s: string) => s.split(/(\*\*.+?\*\*|`[^`]+`)/g).map((part, i) =>
  i % 2 === 0 ? <Fragment key={i}>{part}</Fragment> : part[0] === '`' ? <code key={i}>{part.slice(1, -1)}</code> : <strong key={i}>{rich(part.slice(2, -2))}</strong>)

const text = (t: DocTopic) => [t.title, t.summary, ...t.sections.flatMap(s => [s.title, s.text ?? '', ...(s.steps ?? []), ...(s.tips ?? [])])].join(' ').toLowerCase()

export default function Docs() {
  const s = useStyles()
  const [query, setQuery] = useState('')
  const [id, setId] = useState(() => { try { return localStorage.getItem('doc') || DOCS[0].id } catch { return DOCS[0].id } })
  const heading = useRef<HTMLHeadingElement>(null)
  const found = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean)
    return words.length ? DOCS.filter(t => { const all = text(t); return words.every(w => all.includes(w)) }) : DOCS
  }, [query])
  const topic = found.find(t => t.id === id) ?? found[0]

  const open = (next: string) => {
    setId(next)
    try { localStorage.setItem('doc', next) } catch { /* ignore */ }
    requestAnimationFrame(() => { heading.current?.focus({ preventScroll: true }); heading.current?.scrollIntoView({ block: 'nearest' }) })
  }
  useEffect(() => { if (topic && topic.id !== id) setId(topic.id) }, [topic, id])

  return (
    <Page title="Help" actions={
      <Input aria-label="Search help" contentBefore={<Search20Regular />} placeholder="Search, e.g. domain, backup, VPN" value={query} onChange={(_, d) => setQuery(d.value)} style={{ minWidth: 0, width: 280, maxWidth: '100%' }} />
    }>
      {!topic ? <Empty title="Nothing found">Try another word, such as "deploy", "firewall" or "restore".</Empty> : (
        <div className={s.layout}>
          <nav aria-label="Help topics" className={s.list}>
            {found.map(t => (
              <button key={t.id} className={mergeClasses(s.item, t.id === topic.id && s.selected)} aria-current={t.id === topic.id ? 'page' : undefined} onClick={() => open(t.id)}>
                {t.title}
              </button>
            ))}
          </nav>
          <Card className={s.article}>
            <article className={s.body}>
              <h2 ref={heading} tabIndex={-1} className={s.h2}>{topic.title}</h2>
              <p className={s.summary}>{topic.summary}</p>
              {topic.page && (
                <Button appearance="primary" icon={<ArrowRight20Regular />} iconPosition="after" onClick={() => { location.hash = topic.page! }}>
                  Open {PAGE_NAME[topic.page]}
                </Button>
              )}
              {topic.sections.map(sec => (
                <section key={sec.title}>
                  <h3 className={s.h3}>{sec.title}</h3>
                  {sec.image && <img className={s.shot} src={shot(sec.image)} alt={`Screenshot: ${topic.title}, ${sec.title}`} loading="lazy" />}
                  {sec.text && <Text as="p" block>{rich(sec.text)}</Text>}
                  {sec.steps && <ol className={s.ol}>{sec.steps.map((x, i) => <li key={i}>{rich(x)}</li>)}</ol>}
                  {sec.tips && <ul className={s.ol}>{sec.tips.map((x, i) => <li key={i}>{rich(x)}</li>)}</ul>}
                </section>
              ))}
            </article>
          </Card>
        </div>
      )}
    </Page>
  )
}
