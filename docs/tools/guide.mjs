// Writes docs/guide/*.md from the in-app Help (desktop/src/docs.ts), so both say the same thing.
//   node docs/tools/guide.mjs          write the guide
//   node docs/tools/guide.mjs --check  fail if it is out of date or a screenshot is missing or unused
import fs from 'node:fs'
import path from 'node:path'

const root = path.resolve(import.meta.dirname, '../..')
const { DOCS } = await import(new URL('../../desktop/src/docs.ts', import.meta.url))
const shots = path.join(root, 'docs/images/guide')
const out = path.join(root, 'docs/guide')
const check = process.argv.includes('--check')

// everything outside `code` is plain text to Markdown; ** stays as bold
const md = s => s.split(/(`[^`]+`)/g).map((p, i) => i % 2 ? p : p.replace(/\\/g, '\\\\').replace(/</g, '&lt;').replace(/(?<!\*)\*(?!\*)/g, '\\*')).join('')

const used = new Set()
const files = {}
for (const [n, t] of DOCS.entries()) {
  const out = [`# ${t.title}`, md(t.summary)]
  for (const s of t.sections) {
    out.push(`## ${s.title}`)
    if (s.image) { used.add(s.image); out.push(`![${t.title}: ${s.title}](../images/guide/${s.image}.webp)`) }
    if (s.text) out.push(md(s.text))
    if (s.steps) out.push(s.steps.map((x, i) => `${i + 1}. ${md(x)}`).join('\n'))
    if (s.tips) out.push(s.tips.map(x => `- ${md(x)}`).join('\n'))
  }
  const link = (o, label) => o ? `${label}: [${o.title}](${o.id}.md)` : null
  out.push('---', ['[All topics](README.md)', link(DOCS[n - 1], 'Previous'), link(DOCS[n + 1], 'Next')].filter(Boolean).join(' · '))
  files[`${t.id}.md`] = out.join('\n\n') + '\n'
}
files['README.md'] = [
  '# Techomato Cloud user guide',
  'The same text as the **Help** page in the app. Screenshots show made-up sample data.',
  DOCS.map(t => `- [${t.title}](${t.id}.md) — ${md(t.summary.split(/(?<=\.)\s/)[0])}`).join('\n'),
  '_Generated from `desktop/src/docs.ts` by `node docs/tools/guide.mjs`. Edit that file, not these pages._',
].join('\n\n') + '\n'

const have = fs.readdirSync(shots).filter(f => f.endsWith('.webp')).map(f => f.slice(0, -5))
const problems = [
  ...[...used].filter(x => !have.includes(x)).map(x => `missing screenshot: ${x}`),
  ...have.filter(x => !used.has(x)).map(x => `unused screenshot: ${x}`),
]
if (check) {
  const old = fs.existsSync(out) ? fs.readdirSync(out) : []
  for (const f of new Set([...old, ...Object.keys(files)])) {
    const now = old.includes(f) ? fs.readFileSync(path.join(out, f), 'utf8').replace(/\r\n/g, '\n') : undefined
    if (now !== files[f]) problems.push(`out of date: docs/guide/${f}`)
  }
} else {
  fs.rmSync(out, { recursive: true, force: true })
  fs.mkdirSync(out, { recursive: true })
  for (const [f, text] of Object.entries(files)) fs.writeFileSync(path.join(out, f), text)
}
console.log(`${DOCS.length} topics, ${used.size} screenshots`)
if (problems.length) { console.error(problems.join('\n')); process.exit(1) }
