// Retakes the Help screenshots: node docs/tools/screenshots.mjs [name-filter]
// Runs the real desktop UI in headless Chrome against a stand-in Core that answers with made-up data.
// Needs Node 22+, Chrome, and ports 7878 and 5173 free. Set CHROME to use another browser.
import { spawn } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../..', import.meta.url))
const out = join(root, 'docs/images/guide')
const CHROME = process.env.CHROME ?? (process.platform === 'win32' ? 'C:/Program Files/Google/Chrome/Application/chrome.exe' : 'google-chrome')
const sleep = ms => new Promise(r => setTimeout(r, ms))

// ---- made-up data (documentation address ranges, example.com) ----
const now = Math.floor(Date.now() / 1000)
const ago = s => now - s
const GB = 1024 ** 3, MB = 1024 ** 2
const wave = (i, base, amp, k = 7) => Math.max(0, base + Math.sin(i / k) * amp + Math.sin(i / 2.3) * amp / 3)
const history = Array.from({ length: 60 }, (_, i) => ({
  ts: ago(120 - i * 2), cpu: wave(i, 24, 11), cores: Array.from({ length: 8 }, (_, c) => wave(i + c * 3, 25, 18)),
  mem_used: (6.4 + Math.sin(i / 9) / 3) * GB, mem_total: 16 * GB, swap_used: 210 * MB, swap_total: 4 * GB,
  net_rx: wave(i, 900e3, 500e3), net_tx: wave(i, 320e3, 200e3, 5), disk_read: wave(i, 2e6, 1.5e6, 4), disk_write: wave(i, 1e6, 800e3, 6),
  cpu_temp: 52, uptime: 1_036_800, load: [0.84, 0.72, 0.65], gpus: [],
}))
const metrics = Array.from({ length: 200 }, (_, i) => ({ ts: ago((200 - i) * 430), cpu: wave(i, 28, 14), mem: wave(i, 45, 6, 20), disk: 38 + i / 100, rx: wave(i, 700e3, 400e3), tx: 200e3, load: 0.8, temp: 52 }))
const IPV6 = '2001:db8:12:34::10', IPV4 = '203.0.113.25', LAN = '192.168.1.50'
const deploys = [
  { id: 'd1', ts: ago(260000), commit: '4be1a07', image: 'tc-app-shop:1', status: 'superseded', reason: 'manual' },
  { id: 'd2', ts: ago(90000), commit: '9c2f8d1', image: 'tc-app-shop:2', status: 'failed', reason: 'new commit' },
  { id: 'd3', ts: ago(3600), commit: 'a71d3e9', image: 'tc-app-shop:3', status: 'live', reason: 'new commit' },
]
const app = (o) => ({
  name: 'shop', environment: 'production', source: 'git', repo: 'https://github.com/example/shop.git', branch: 'main', root_dir: '', image: '', port: 3000,
  domains: ['shop.example.com'], https: true, vpn_only: false, dns: 'aaaa', env: { NODE_ENV: 'production', DATABASE_URL: 'postgresql://…' }, build_env: {}, replicas: 2, cpus: '1.0', memory: '512m',
  health_path: '/health', auto_deploy: true, stopped: false, deploys, created: ago(900000), path: '', workers: [{ name: 'queue', command: 'node worker.js', replicas: 1 }],
  cron: [{ name: 'cleanup', command: 'node cleanup.js', every_minutes: 1440, last_run: ago(7200), last_ok: true }], deploy_token: 'example-token', preview_of: '',
  runtime: 'node', runtime_version: '24', install_cmd: '', build_cmd: '', start_cmd: '', output_dir: '', dockerfile: '', ...o,
})
const apps = [app({}), app({ name: 'admin', domains: ['admin.example.com'], vpn_only: true, https: false, replicas: 1, runtime: 'python', runtime_version: '3.12', workers: [], cron: [] }),
  app({ name: 'blog', domains: ['www.example.com'], runtime: 'static', replicas: 1, workers: [], cron: [], deploys: [deploys[2]] })]
const RT = (id, name, description, versions, port, fields, install = '', build = '', start = '', output = '', note = '') => ({ id, name, description, versions, port, fields, install, build, start, output, note })
const runtimes = [
  RT('node', 'Node.js', 'Express, Next.js, NestJS, Nuxt, Remix…', ['24', '22', '20'], 3000, ['install', 'build', 'start'], 'npm ci', 'npm run build --if-present', 'npm start', '', 'npm, pnpm or yarn is picked from your lock file. The app must listen on $PORT.'),
  RT('python', 'Python', 'Django, FastAPI, Flask…', ['3.12', '3.13', '3.11'], 8000, ['install', 'build', 'start']),
  RT('go', 'Go', 'Any Go module', ['1.25'], 8080, ['build', 'start']), RT('java', 'Java · Spring Boot', 'Maven or Gradle, runs the built jar', ['21'], 8080, ['build', 'start']),
  RT('dotnet', '.NET · ASP.NET Core', 'Web APIs, MVC, Blazor Server', ['10.0'], 8080, ['build', 'start']), RT('php', 'PHP', 'Laravel, Symfony, WordPress, plain PHP', ['8.3'], 8080, ['docroot']),
  RT('ruby', 'Ruby', 'Rails, Sinatra, any Rack app', ['3.4'], 3000, ['install', 'build', 'start']), RT('static', 'Static site', 'HTML, or React / Vue / Angular / Svelte builds', ['24'], 8080, ['build', 'output']),
  RT('dockerfile', 'Dockerfile', 'Your own Dockerfile in the repository', [], 8080, ['dockerfile']), RT('image', 'Docker image', 'A ready image from any registry', [], 8080, ['image']),
  RT('auto', 'Auto-detect', 'Uses a Dockerfile if present, otherwise Buildpacks', [], 8080, []),
]
const T = (id, name, category, description, port, o = {}) => ({ id, name, category, description, port, domains: true, host_network: false, recording: false, vpn_capable: true, ...o })
const templates = [
  T('jellyfin', 'Jellyfin', 'Media', 'Stream your movies, shows and music to any device.', 8096),
  T('nextcloud', 'Nextcloud', 'Files', 'Files, calendar, contacts and office in your own cloud.', 8090),
  T('gitea', 'Gitea', 'Developer', 'Lightweight Git hosting with pull requests, issues and CI.', 3000),
  T('vaultwarden', 'Vaultwarden', 'Security', 'Password manager compatible with the Bitwarden apps.', 8222),
  T('syncthing', 'Syncthing', 'Files', 'Keep folders in sync between this server, laptops and phones.', 8384),
  T('homeassistant', 'Home Assistant', 'Home', 'Home automation that finds the devices on your network.', 8123, { domains: false, host_network: true, vpn_capable: false }),
  T('n8n', 'n8n', 'Automation', 'Visual workflow automation connecting hundreds of apps.', 5678),
  T('livekit', 'LiveKit', 'Communication', 'Video calls, huddles and screen sharing for your own applications, with optional recording.', 7880, { host_network: true, recording: true, vpn_capable: false }),
]
const installed = [
  { name: 'nextcloud', template: 'nextcloud', has_credentials: true, domain: 'files.example.com', https: true, port: 8090, reach: 'both', state: 'running', dns: 'aaaa', vpn_capable: true },
  { name: 'jellyfin', template: 'jellyfin', has_credentials: false, domain: '', https: false, port: 8096, reach: 'both', state: 'running', vpn_capable: true },
  { name: 'n8n', template: 'n8n', has_credentials: true, domain: 'flows.example.com', https: false, port: 5678, reach: 'both', state: 'stopped', vpn_only: true, vpn_capable: true },
]
const db = (name, engine, version, port, o = {}, x = {}) => ({
  db: { name, engine, version, user: 'tc', password: 'example-password', database: name, host_port: 0, public: false, created: ago(500000), ...o },
  state: 'running', status: 'Up 12 days', stats: '0.4% CPU · 142MiB', internal_url: `${engine === 'mongo' ? 'mongodb' : engine === 'redis' ? 'redis' : engine === 'postgres' ? 'postgresql' : 'mysql'}://tc:example-password@tc-db-${name}:${port}/${name}`,
  external_url: null, tls_cert: null, versions: [version], ...x,
})
const databases = [
  db('shopdb', 'postgres', '17', 5432),
  db('analytics', 'postgres', '16', 5432, { vpn_only: true, host_port: 5433 }, { external_url: 'postgresql://tc:example-password@10.88.0.1:5433/analytics' }),
  db('cache', 'redis', '7.4', 6379),
]
const domains = [
  { domain: 'shop.example.com', app: 'shop', records: [{ type: 'AAAA', value: IPV6, proxied: true }], auto: true, resolves_to: ['2001:db8:ffff::1'], proxied: true, points_here: true },
  { domain: 'admin.example.com', app: 'admin', records: [{ type: 'A', value: '10.88.0.1', proxied: false }], auto: true, resolves_to: ['10.88.0.1'], proxied: false, points_here: true },
  { domain: 'old.example.com', app: 'blog', records: [{ type: 'AAAA', value: IPV6, proxied: true }], auto: false, resolves_to: [], proxied: false, points_here: false },
]
const probe = (port, name, reachable) => ({ port, protocol: 'TCP', for: name, reachable, error: null })
const mapping = (port, protocol, name) => ({ port, protocol, for: name, ok: true, error: null })

const API = {
  health: { version: '0.1.3' },
  alerts: [{ ts: ago(5400), level: 'error', title: 'Uptime: shop', message: 'https://shop.example.com/health stopped answering' }],
  'system/history': history,
  'system/metrics': history[history.length - 1],
  'system/details': {
    sensors: [
      { label: 'coretemp Package id 0', temp: 52, max: 71, critical: 100 }, { label: 'nvme Composite Samsung SSD 980 PRO', temp: 41, max: 58, critical: 84.8 },
      { label: 'coretemp Core 0', temp: 50, max: 69, critical: 100 }, { label: 'coretemp Core 1', temp: 48, max: 66, critical: 100 },
      { label: 'iwlwifi_1 temp1', temp: 38, max: null, critical: null }, { label: 'acpitz temp1', temp: 27.8, max: null, critical: 105 },
    ],
    interfaces: [
      { name: 'enp3s0', rx: 1.2e6, tx: 0.2e6, rx_total: 84 * GB, tx_total: 21 * GB },
      { name: 'wg0', rx: 0.1e6, tx: 0.01e6, rx_total: 410 * MB, tx_total: 1.2 * GB },
      { name: 'docker0', rx: 12e3, tx: 30e3, rx_total: 2 * GB, tx_total: 3 * GB },
    ],
    disks: [
      { name: '/dev/nvme0n1p2', mount: '/', fs: 'ext4', total: 476 * GB, available: 295 * GB, read: 1.8e6, write: 0.6e6 },
      { name: '/dev/sda1', mount: '/mnt/backup', fs: 'ext4', total: 1800 * GB, available: 1400 * GB, read: 0, write: 0.2e6 },
    ],
    freq: [4400, 4380, 3900, 800, 4400, 1200, 800, 3100], processes: 312, mem_available: 8.9 * GB, mem_free: 1.6 * GB, boot: ago(1_036_800),
  },
  'system/info': {
    hostname: 'homeserver', os: 'Ubuntu 24.04 LTS', kernel: '6.8.0', cpu: 'Intel Core i5-12400', cores_physical: 6, cores_logical: 12, mem_total: 16 * GB, gpus: [], arch: 'x86_64', core_version: '0.1.3',
    virtualization: { cpu_support: true, kvm: true },
    disks: [{ name: '/dev/nvme0n1p2', mount: '/', fs: 'ext4', kind: 'SSD', total: 476 * GB, available: 295 * GB }, { name: '/dev/sda1', mount: '/mnt/backup', fs: 'ext4', kind: 'HDD', total: 1862 * GB, available: 1410 * GB }],
    networks: [{ name: 'enp3s0', mac: '00:00:5e:00:53:01', ips: [`${LAN}/24`, `${IPV6}/64`], rx_total: 84 * GB, tx_total: 21 * GB }, { name: 'wg0', mac: '—', ips: ['10.88.0.1/24'], rx_total: 410 * MB, tx_total: 1.2 * GB }],
  },
  'system/processes': [['postgres', 2210, 4.2, 310], ['node server.js', 3301, 7.9, 198], ['dockerd', 901, 2.1, 120], ['jellyfin', 4410, 12.4, 640], ['traefik', 1502, 0.8, 88], ['techomato-core', 812, 0.6, 24], ['smbd', 1802, 0.1, 22]]
    .map(([name, pid, cpu, mem]) => ({ name, pid, cpu, mem: mem * MB, user: pid < 1000 ? '0' : '1000' })),
  'metrics/history': metrics,
  'metrics/report': { now, cpu: { avg: 27.4, peak: { value: 82.1, ts: ago(30000) } }, memory: { avg: 44.9, peak: { value: 61.3, ts: ago(52000) } }, disk: { start: 37.8, latest: 38.1 }, temperature: { peak: 68 }, network: { received: 41 * GB, sent: 9 * GB }, deploys: { total: 3, failed: 1 }, task_failures: 0, uptime: [{ name: 'shop', uptime: 99.93, checks: 1440 }] },
  audit: [['asha', 'POST', '/api/apps/shop/deploy', 200, 3600], ['asha', 'POST', '/api/databases', 200, 7300], ['ravi', 'POST', '/api/firewall/rules', 403, 20000], ['asha', 'POST', '/api/catalog/nextcloud', 200, 90000]]
    .map(([user, method, path, status, s]) => ({ ts: ago(s), user, method, path, status })),
  apps,
  'apps/status': { shop: { running: 2, total: 2 }, admin: { running: 1, total: 1 }, blog: { running: 1, total: 1 } },
  'apps/shop': apps[0],
  'apps/shop/overview': {
    dns_auto: true, domains: [domains[0]], deploys: { total: 3, failed: 1, last: deploys[2], live: deploys[2] },
    instances: [1, 2].map(n => ({ id: `c${n}`, name: `tc-app-shop-${n}`, state: 'running', status: 'Up 1 hour (healthy)', image: 'tc-app-shop:3', cpu: 3.4 * n, memory: 120 * MB * n, network: 80 * MB })),
  },
  'apps/shop/traffic': Array.from({ length: 60 }, (_, i) => ({ ts: ago((60 - i) * 60), rps: wave(i, 4, 2.5), errors: i % 17 === 0 ? 0.05 : 0 })),
  'apps/shop/logs': '=== Cloning https://github.com/example/shop.git (main)\n=== Building with Node.js 24\nadded 214 packages in 9s\n=== Starting 2 instances\n=== Health check /health: OK\n=== Live\n',
  runtimes,
  catalog: { templates, installed },
  'compose/nextcloud/credentials': [{ label: 'MARIADB_ROOT_PASSWORD', value: 'x' }, { label: 'MARIADB_PASSWORD', value: 'x' }, { label: 'MYSQL_PASSWORD', value: 'x' }, { label: 'Admin user', value: 'admin' }, { label: 'Admin password', value: 'x' }],
  databases,
  'databases/engines': [{ id: 'postgres', versions: ['17', '16', '15', '14'], port: 5432 }, { id: 'mysql', versions: ['8.4', '8.0'], port: 3306 }, { id: 'redis', versions: ['7.4'], port: 6379 }],
  'databases/shopdb/backups': { dir: '/var/lib/techomato/db-backups/shopdb', files: [{ file: `${ago(3600)}.dump`, size: 48 * MB }, { file: `${ago(90000)}.dump`, size: 46 * MB }] },
  containers: {
    containers: [['tc-app-shop-1', 'tc-app-shop:3', 'running', 'Up 1 hour', ''], ['tc-db-shopdb', 'postgres:17', 'running', 'Up 12 days', '5432/tcp'], ['techomato-traefik', 'traefik:v3', 'running', 'Up 12 days', '0.0.0.0:80->80/tcp, 0.0.0.0:443->443/tcp'], ['whoami', 'traefik/whoami', 'exited', 'Exited (0) 2 days ago', '']]
      .map(([Names, Image, State, Status, Ports], i) => ({ ID: `a${i}b2c3`, Names, Image, State, Status, Ports })),
    stats: [{ Name: 'tc-app-shop-1', ID: 'a0', CPUPerc: '3.4%', MemUsage: '120MiB / 512MiB' }, { Name: 'tc-db-shopdb', ID: 'a1', CPUPerc: '0.4%', MemUsage: '142MiB / 15.6GiB' }],
  },
  'containers/engines': { docker: '28.3', podman: '4.9' },
  images: [['postgres', '17', '438MB'], ['traefik', 'v3', '224MB'], ['nextcloud', 'stable', '1.3GB']].map(([Repository, Tag, Size], i) => ({ ID: `sha${i}`, Repository, Tag, Size, CreatedSince: '2 weeks ago' })),
  volumes: [{ Name: 'tc-db-shopdb', Driver: 'local', Scope: 'local' }],
  networks: [{ Name: 'techomato', Driver: 'bridge', Scope: 'local', ID: 'f1e2d3' }],
  compose: { managed: ['nextcloud', 'jellyfin', 'monitoring'], projects: [{ Name: 'nextcloud', Status: 'running(3)' }, { Name: 'jellyfin', Status: 'running(1)' }, { Name: 'monitoring', Status: 'running(2)' }] },
  registries: ['ghcr.io'],
  'container-backups': [{ name: 'whoami-2026-12-01', size: 62 * MB, files: ['image.tar', 'volume-data.tar'] }],
  vms: [{ name: 'ubuntu-dev', state: 'running', 'cpu(s)': '4', max_memory: '8388608', ips: ['192.168.122.21'], autostart: 'enable' }, { name: 'win11', state: 'shut off', 'cpu(s)': '6', max_memory: '8388608', autostart: 'disable' }, { name: 'debian-base', state: 'shut off', 'cpu(s)': '2', max_memory: '2097152', autostart: 'disable', template: true }],
  'vms/stats': { ts: Date.now(), vms: {} },
  'vms/isos': { dir: '/var/lib/techomato/isos', files: ['ubuntu-24.04-live-server-amd64.iso', 'noble-server-cloudimg-amd64.img'] },
  'vms/isos/status': { downloading: false },
  'vms/os-variants': ['ubuntu24.04', 'debian12', 'win11'],
  storage: {
    devices: [{ type: 'disk', path: '/dev/nvme0n1', name: 'nvme0n1', model: 'Example NVMe 512GB', rota: false, tran: 'nvme', size: 512e9 }, { type: 'disk', path: '/dev/sda', name: 'sda', model: 'Example HDD 2TB', rota: true, tran: 'sata', size: 2e12 }],
    smart: { '/dev/nvme0n1': { passed: true, temperature: 41, power_on_hours: 4210 }, '/dev/sda': { passed: true, temperature: 34, power_on_hours: 11020 } },
    volume_groups: [{ vg_name: 'data', vg_size: String(900 * GB), vg_free: String(600 * GB) }], logical_volumes: [{ vg_name: 'data', lv_name: 'media', lv_size: String(300 * GB) }], raid: null,
  },
  shares: [{ name: 'media', path: '/srv/media', read_only: false, nfs: false, nfs_clients: '', smb: true, smb_users: ['asha'] }, { name: 'projects', path: '/srv/projects', read_only: true, nfs: true, nfs_clients: '192.168.1.0/24', smb: false, smb_users: [] }],
  s3: { enabled: true, state: 'running', endpoint: `http://${LAN}:3900`, internal_endpoint: 'http://techomato-s3:3900', region: 'garage', path: '/srv/objects', port: 3900, reach: 'ipv4', buckets: ['uploads', 'backups'], keys: ['uploads-key'] },
  files: { entries: [['apps', true, 0], ['media', true, 0], ['projects', true, 0], ['uploads', true, 0], ['notes.txt', false, 2048], ['site.zip', false, 4_800_000]].map(([name, dir, size], i) => ({ name, dir, size, modified: ago(3600 * (i + 1)) })) },
  proxy: { proxy: 'running', settings: { acme_email: 'admin@example.com' } },
  connectivity: { public_ip: IPV4, public_ipv6: IPV6, local_ip: LAN, router_ip: '100.64.12.8', nat: 'cgnat', domains },
  'router-ports': { enabled: false, ports: [], ipv6: [{ protocol: 'TCP', port: 80, for: 'web' }, { protocol: 'TCP', port: 443, for: 'web' }, { protocol: 'UDP', port: 51820, for: 'VPN' }] },
  reachability: { ip: IPV4, ip6: IPV6, ts: ago(600), ports: [probe(80, 'web', false), probe(443, 'web', false)], ports6: [probe(80, 'web', true), probe(443, 'web', true)] },
  tunnel: { status: null },
  'custom-ports': [{ port: 7881, proto: 'tcp', note: 'LiveKit', reach: 'both' }, { port: 7882, proto: 'udp', note: 'LiveKit', reach: 'both' }],
  ipv6: { containers: true, blocker: null },
  dns: { configured: true, token: true, ipv4: IPV4, ipv6: IPV6, status: {} },
  firewall: { active: true, defaults: 'Incoming: deny · Outgoing: allow.', rules: [['22/tcp', 'LIMIT IN'], ['80/tcp', 'ALLOW IN'], ['443/tcp', 'ALLOW IN'], ['51820/udp', 'ALLOW IN']].map(([to, action], i) => ({ number: i + 1, to, action, from: 'Anywhere' })) },
  vpn: { configured: true, running: true, port: 51820, endpoint: IPV6, peers: [{ name: 'laptop', ip: '10.88.0.2', handshake: ago(40), tx: 84 * MB, rx: 12 * MB }, { name: 'phone', ip: '10.88.0.3', handshake: ago(86400), tx: 6 * MB, rx: MB }] },
  'remote-desktop': { available: true, rdp_enabled: true, service_active: true, port: 3389, username: 'asha' },
  lb: [{ name: 'api', kind: 'http', domains: ['api.example.com'], https: true, port: 0, backends: ['http://192.168.1.61:8080', 'http://192.168.1.62:8080'], health_path: '/health', sticky: false, rate_limit: 20, rate_burst: 40 }, { name: 'pg', kind: 'tcp', domains: [], https: false, port: 6432, backends: ['192.168.1.61:5432'], health_path: '', sticky: false, rate_limit: 0, rate_burst: 0, reach: 'ipv4' }],
  'lb/metrics': { 'lb-api': { '2xx': 18240, '4xx': 112, '5xx': 3 } },
  security: { fail2ban: { currently_banned: 2, total_banned: 37, banned_ips: ['198.51.100.7', '198.51.100.99'] }, ssh: { port: '22', password_auth: 'yes', root_login: 'no' }, updates: { pending: 6, security: 2 }, unattended_upgrades: true },
  backups: {
    config: { repo: '/mnt/backup/techomato', password: '********', paths: ['/srv', '/var/lib/techomato'], excludes: ['*.tmp'], env: [], keep_daily: 7, keep_weekly: 4, keep_monthly: 6, running: false, last_run: ago(21600), last_result: 'Saved snapshot 1f9c2ab4' },
    default_paths: ['/srv'], snapshots: [3, 2, 1].map(d => ({ short_id: `1f9c2ab${d}`, id: `s${d}`, time: new Date((now - d * 86400) * 1000).toISOString(), paths: ['/srv', '/var/lib/techomato'], hostname: 'homeserver' })),
  },
  tasks: { tasks: [
    ['Nightly backup', 'backup', '', 1440, '', 'Saved snapshot 1f9c2ab4'], ['Shop uptime', 'uptime', '', 1, 'https://shop.example.com/health', '200 OK'], ['Disk space', 'alert-disk', '', 5, '', '38% used'],
  ].map(([name, kind, target, every_minutes, url, last_result], i) => ({ id: `t${i}`, name, kind, target, every_minutes, threshold: 90, webhook: '', enabled: true, email: i < 2, url, last_run: ago(600 * (i + 1)), last_result, history: [[ago(600), true, last_result]] })) },
  services: {
    units: [['docker.service', 'Docker Application Container Engine', 'active', 'running'], ['ssh.service', 'OpenBSD Secure Shell server', 'active', 'running'], ['techomato-core.service', 'Techomato Cloud Core', 'active', 'running'], ['wg-quick@wg0.service', 'WireGuard via wg-quick', 'active', 'exited'], ['smbd.service', 'Samba SMB Daemon', 'active', 'running'], ['bluetooth.service', 'Bluetooth service', 'inactive', 'dead']]
      .map(([unit, description, active, sub]) => ({ unit, description, active, sub, load: 'loaded' })),
    files: ['docker', 'ssh', 'techomato-core', 'wg-quick@wg0', 'smbd'].map(u => ({ unit_file: `${u}.service`, state: 'enabled' })),
  },
  logs: [['sshd.service', '4', 'Failed password for invalid user test from 198.51.100.7'], ['docker.service', '3', 'Health check for container whoami failed'], ['techomato-core.service', '4', 'Router did not answer over UPnP']]
    .map(([unit, priority, message], i) => ({ ts: String((now - 300 * (i + 1)) * 1e6), unit, priority, message, pid: '1' })).reverse(),
  'system/updates': { version: '0.1.3', release: '0.1.3', available: 0, signed_only: true, releases: ['0.1.3', '0.1.2', '0.1.1'], update_log: '', repair_log: '' },
  smtp: { url: 'smtp://smtp.example.com:587', username: 'cloud@example.com', password: '********', from: 'cloud@example.com', to: 'admin@example.com', everything: false },
  me: { user: 'asha', role: 'admin', mfa: false },
  users: { users: { asha: 'admin', ravi: 'operator', meera: 'viewer' } },
  keys: { address: '10.88.0.1:7878', remote_api: true, keys: [{ name: 'github-ci', prefix: 'tc_ab12', role: 'operator', last_used: ago(3600) }] },
  groups: { developers: 'operator' },
  access: [{ ts: ago(120), user: 'asha', via: 'socket', role: 'admin' }, { ts: ago(3600), user: 'github-ci', via: 'api', role: 'operator' }],
}

const mock = createServer((req, res) => {
  const key = req.url.split('?')[0].replace(/^\/api\//, '')
  const body = req.method === 'GET' ? API[key] : {}
  if (body === undefined) console.warn('  no sample data for', req.url)
  res.writeHead(body === undefined ? 404 : 200, { 'Content-Type': 'application/json' })
  res.end(typeof body === 'string' ? body : JSON.stringify(body ?? null))
})

// ---- the pictures: [name, page, ...steps]; a step is a button, tab or row label to click ----
const install = (t, ...more) => [`catalog-${t}`, 'catalog', { install: t }, ...more]
const SHOTS = [
  ['home', 'home'], ['monitor', 'monitor'], ['search', 'home', { key: 'k' }],
  ['apps', 'apps'], ['apps-new', 'apps', 'New app'], ['apps-overview', 'apps/shop'], ['apps-deploys', 'apps/shop', 'Deploys'],
  ['catalog', 'catalog'], ...templates.map(t => install(t.id)), ['catalog-credentials', 'catalog', 'Credentials'], ['catalog-settings', 'catalog', 'Settings#2'],
  ['databases', 'databases'], ['databases-new', 'databases', 'New database'], ['databases-menu', 'databases', 'More actions for shopdb'],
  ['containers', 'containers'], ['containers-new', 'containers', 'New container'], ['containers-images', 'containers', 'Images'], ['containers-compose', 'containers', 'Compose'],
  ['vms', 'vms'], ['vms-new', 'vms', 'New VM'],
  ['storage', 'storage'], ['shares', 'shares'], ['shares-new', 'shares', 'New share'], ['s3', 's3'], ['files', 'files'],
  ['network-internet', 'network', 'Internet & HTTPS'], ['network-dns', 'network', 'Domains & DNS'], ['network-firewall', 'network', 'Firewall'], ['network-vpn', 'network', 'VPN'], ['network-remote', 'network', 'Remote desktop'],
  ['balancers', 'lb'], ['balancers-new', 'lb', 'New load balancer'],
  ['security', 'security'], ['backups', 'backups'], ['automation', 'automation'], ['automation-new', 'automation', 'New task'],
  ['services', 'services'], ['logs', 'logs'], ['system-updates', 'system', 'Updates & repair'], ['system-email', 'system', 'Email alerts'],
  ['settings', 'settings'],
]

const only = process.argv[2]
const profile = mkdtempSync(join(tmpdir(), 'tc-shots-'))
await new Promise((ok, no) => mock.once('error', no).listen(7878, '127.0.0.1', ok))
const vite = spawn(process.execPath, ['node_modules/vite/bin/vite.js', '--host', '127.0.0.1'], { cwd: join(root, 'desktop'), stdio: 'ignore' })
const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=9333', `--user-data-dir=${profile}`, '--hide-scrollbars', '--no-first-run', 'about:blank'], { stdio: 'ignore' })
let failed = 0
try {
  const until = async fn => { for (let i = 0; i < 100; i++) { try { const v = await fn(); if (v) return v } catch { /* not up yet */ } await sleep(200) } throw new Error('timed out') }
  await until(async () => (await fetch('http://127.0.0.1:5173/')).ok)
  const target = await until(async () => (await (await fetch('http://127.0.0.1:9333/json')).json()).find(t => t.type === 'page'))
  const ws = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise(r => ws.addEventListener('open', r))
  const waiting = new Map()
  let id = 0
  ws.addEventListener('message', e => { const m = JSON.parse(e.data); waiting.get(m.id)?.(m); waiting.delete(m.id) })
  const cdp = (method, params = {}) => new Promise((ok, no) => { waiting.set(++id, m => m.error ? no(new Error(m.error.message)) : ok(m.result)); ws.send(JSON.stringify({ id, method, params })) })
  const js = async expression => (await cdp('Runtime.evaluate', { expression, returnByValue: true })).result.value
  const size = height => cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height, deviceScaleFactor: 1, mobile: false })
  const click = label => {
    const [text, nth] = label.split('#')
    return until(() => js(`(() => { const e = [...document.querySelectorAll('main button, main [role=tab], main [role=row], [role=dialog] button')]
      // an unselected tab holds its label twice
      .filter(e => [${JSON.stringify(text)}, ${JSON.stringify(text + text)}].includes((e.getAttribute('aria-label') || e.textContent).trim()))[${(+nth || 1) - 1}]; e?.click(); return !!e })()`))
  }
  mkdirSync(out, { recursive: true })
  await cdp('Page.enable')
  for (const [name, page, ...steps] of SHOTS) {
    if (only && !name.includes(only)) continue
    try {
      await size(860)
      await cdp('Page.navigate', { url: 'about:blank' })
      await cdp('Page.navigate', { url: `http://127.0.0.1:5173/#${page}` })
      await until(() => js(`!!document.querySelector('main h1, main h2, main button') && !document.querySelector('main [role=progressbar]')`))
      await js(`localStorage.clear()`)
      await sleep(1200)
      for (const step of steps) {
        if (step.key) await js(`window.dispatchEvent(new KeyboardEvent('keydown', { key: '${step.key}', ctrlKey: true }))`)
        else if (step.install) {
          const n = templates.findIndex(t => t.id === step.install)
          await until(() => js(`(() => { const b = [...document.querySelectorAll('main button')].filter(b => /^Install( another)?$/.test(b.textContent.trim()))[${n}]; b?.click(); return !!b })()`))
        } else await click(step)
        await sleep(900)
      }
      // a whole page, or a whole dialog: grow the window until nothing is cut off
      await js(`document.querySelectorAll('[role=dialog] [style*="max-height"]').forEach(e => e.style.maxHeight = 'none')`)
      const height = await js(`(() => { const d = document.querySelector('[role=dialog]')
        if (!d) return Math.ceil(document.querySelector('main').scrollHeight + 48)
        const inner = [...d.querySelectorAll('*')].reduce((n, e) => Math.max(n, /auto|scroll/.test(getComputedStyle(e).overflowY) ? e.scrollHeight - e.clientHeight : 0), 0)
        return Math.ceil((d.scrollHeight + inner) / 0.9) + 60 })()`)
      await size(Math.min(3200, Math.max(steps.length && await js(`!!document.querySelector('[role=dialog]')`) ? 640 : 860, height)))
      await sleep(500)
      const shot = await cdp('Page.captureScreenshot', { format: 'webp', quality: 82 })
      writeFileSync(join(out, `${name}.webp`), Buffer.from(shot.data, 'base64'))
      console.log('✓', name)
    } catch (e) { failed++; console.error('✗', name, e.message) }
  }
  ws.close()
} finally {
  vite.kill(); chrome.kill(); mock.close()
  await sleep(800)
  try { rmSync(profile, { recursive: true, force: true }) } catch { /* Chrome still closing */ }
}
process.exit(failed ? 1 : 0)
