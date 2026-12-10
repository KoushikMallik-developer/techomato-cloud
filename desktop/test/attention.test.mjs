// Run: npm test  (Node 24 runs the TypeScript source directly)
import assert from 'node:assert/strict'
import { attention } from '../src/attention.ts'

const now = 1_000_000
const probe = (port, reachable) => ({ port, protocol: 'TCP', for: 'web', reachable })
const texts = items => items.map(i => i.text)

// behind CGNAT: IPv4 blocked but IPv6 open is fine; closed on every family is a problem
assert.deepEqual(texts(attention([], { ports: [probe(80, false)], ports6: [probe(80, true)] }, [], null, now)), [])
assert.deepEqual(texts(attention([], { ports: [probe(80, false)], ports6: [probe(80, false)] }, [], null, now)), ['Not reachable from the internet: 80/TCP'])

// a down alert clears once the same task reports it is back up, and old alerts drop off
const down = { ts: now - 600, level: 'error', title: 'shop is down', message: 'no answer' }
const back = { ts: now - 60, level: 'info', title: 'shop is back up', message: '' }
assert.equal(attention([], null, [], null, now, [down]).length, 1)
assert.equal(attention([], null, [], null, now, [down, back]).length, 0)
assert.equal(attention([], null, [], null, now, [{ ...down, ts: now - 90_000 }]).length, 0)

// problems come before checks
const order = attention([{ name: 'shop', deploys: [{ status: 'failed' }] }], null, [{ domain: 'a.example.com', points_here: false }], null, now)
assert.deepEqual(order.map(i => i.bad), [true, false])

// backups: never run, and a readable "ran N d ago"
assert.equal(attention([], null, [], { repo: '/b', last_run: 0 }, now)[0].text, 'No backup has run yet')
assert.equal(attention([], null, [], { repo: '/b', last_run: Date.now() / 1000 - 2 * 86400 }, Date.now() / 1000)[0].text, 'The last backup ran 2 d ago')
console.log('attention: all checks passed')
