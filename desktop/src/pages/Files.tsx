import {
  Breadcrumb, BreadcrumbButton, BreadcrumbDivider, BreadcrumbItem, Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface,
  DialogTitle, Input, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Text, Textarea, tokens,
} from '@fluentui/react-components'
import { ArrowUp20Regular, Delete20Regular, Document20Regular, Folder20Filled, FolderAdd20Regular, DocumentAdd20Regular, Rename20Regular, ArrowClockwise20Regular } from '@fluentui/react-icons'
import { Fragment, useState } from 'react'
import { bytes, get, post, usePoll } from '../api'
import { Card, ErrorBar, Loading, Page, ago, clickable, confirmAsk, promptAsk, useAction, locked, exact } from '../ui'

const join = (dir: string, name: string) => (dir === '/' ? '' : dir) + '/' + name

export default function Files() {
  const [path, setPath] = useState(() => { try { return localStorage.getItem('files-path') || '/srv' } catch { return '/srv' } })
  const { data, error, loading, refresh } = usePoll(`/api/files?path=${encodeURIComponent(path)}`, 0)
  const [edit, setEdit] = useState<{ path: string; content: string; saved: string } | null>(null)
  // unsaved edits are not thrown away by Close or Esc without asking
  const closeEditor = async () => { if (!edit || edit.content === edit.saved || await confirmAsk('Discard your changes?', `${edit.path} keeps what was last saved.`, 'Discard')) setEdit(null) }
  const act = useAction()
  const go = (p: string) => { setPath(p); try { localStorage.setItem('files-path', p) } catch { /* ignore */ } }
  const parts = path.split('/').filter(Boolean)
  const open = async (p: string) => {
    try { const content = await get<string>(`/api/files/read?path=${encodeURIComponent(p)}`); setEdit({ path: p, content, saved: content }) } catch (e) { act('Open', () => Promise.reject(e)) }
  }
  const op = (label: string, body: object) => act(label, () => post('/api/files', body)).then(refresh)

  return (
    <Page title="Files" actions={<>
      <Button disabled={locked()} icon={<FolderAdd20Regular />} onClick={async () => { const n = await promptAsk('New folder name'); if (n) op('Folder created', { op: 'mkdir', path: join(path, n) }) }}>New folder</Button>
      <Button disabled={locked()} icon={<DocumentAdd20Regular />} onClick={async () => { const n = await promptAsk('New file name'); if (n) setEdit({ path: join(path, n), content: '', saved: '' }) }}>New file</Button>
    </>}>
      <Card style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
        <Button appearance="subtle" icon={<ArrowUp20Regular />} aria-label="Up" disabled={path === '/'} onClick={() => go('/' + parts.slice(0, -1).join('/'))} />
        <Button appearance="subtle" icon={<ArrowClockwise20Regular />} aria-label="Refresh" onClick={refresh} />
        <Breadcrumb aria-label="Path" style={{ flexGrow: 1 }}>
          <BreadcrumbItem><BreadcrumbButton onClick={() => go('/')}>/</BreadcrumbButton></BreadcrumbItem>
          {parts.map((p, i) => (
            <Fragment key={i}>
              {i > 0 && <BreadcrumbDivider />}
              <BreadcrumbItem><BreadcrumbButton current={i === parts.length - 1} onClick={() => go('/' + parts.slice(0, i + 1).join('/'))}>{p}</BreadcrumbButton></BreadcrumbItem>
            </Fragment>
          ))}
        </Breadcrumb>
        <Input aria-label="Go to path" size="small" placeholder="Go to path…" onKeyDown={e => {
          const v = (e.target as HTMLInputElement).value.trim()
          if (e.key === 'Enter' && v) { if (v.startsWith('/')) go(v); else act('Go to path', () => Promise.reject(new Error('Start the path with /, for example /srv/apps'))) }
        }} />
      </Card>
      <ErrorBar error={error} onRetry={refresh} />
      {loading && !data ? <Loading /> : (
        <Card style={{ padding: 0 }}>
          <Table aria-label="Files" size="small">
            <TableHeader><TableRow><TableHeaderCell>Name</TableHeaderCell><TableHeaderCell style={{ width: 120 }}>Size</TableHeaderCell><TableHeaderCell style={{ width: 160 }}>Modified</TableHeaderCell><TableHeaderCell style={{ width: 100 }} /></TableRow></TableHeader>
            <TableBody>
              {(data?.entries ?? []).map((e: any) => {
                const p = join(path, e.name)
                return (
                  <TableRow key={e.name} style={{ cursor: 'default' }}>
                    <TableCell>
                      {/* only the first click of a double-click counts, or the second would open whatever lands under it */}
                      <span {...clickable(() => (e.dir ? go(p) : open(p)))} onClick={ev => { if (ev.detail <= 1) (e.dir ? go(p) : open(p)) }} aria-label={`Open ${e.name}`} style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                        {e.dir ? <Folder20Filled color="#ffb900" /> : <Document20Regular color={tokens.colorNeutralForeground3} />}{e.name}
                      </span>
                    </TableCell>
                    <TableCell>{e.dir ? '' : bytes(e.size)}</TableCell>
                    <TableCell title={exact(e.modified)}>{ago(e.modified)}</TableCell>
                    <TableCell>
                      <Button disabled={locked()} appearance="subtle" size="small" icon={<Rename20Regular />} aria-label={`Rename ${e.name}`} title="Rename" onClick={async () => { const n = await promptAsk(`Rename ${e.name}`, e.name, 'Rename'); if (n && n !== e.name) op('Renamed', { op: 'rename', path: p, to: join(path, n) }) }} />
                      <Button disabled={locked()} appearance="subtle" size="small" icon={<Delete20Regular />} aria-label={`Delete ${e.name}`} title="Delete" onClick={async () => { if (await confirmAsk(`Delete ${e.name}?`, e.dir ? 'The folder and everything in it will be deleted.' : undefined)) op('Deleted', { op: 'delete', path: p }) }} />
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
          {data && !data.entries?.length && <Text block style={{ padding: 16, color: tokens.colorNeutralForeground3 }}>This folder is empty. Add something with New folder or New file.</Text>}
        </Card>
      )}
      <Dialog open={!!edit} onOpenChange={(_, d) => { if (!d.open) closeEditor() }}>
        <DialogSurface style={{ maxWidth: 900, width: '90vw' }}>
          <DialogBody>
            <DialogTitle>{edit?.path}</DialogTitle>
            <DialogContent>
              <Textarea aria-label="File contents" value={edit?.content ?? ''} onChange={(_, d) => edit && setEdit({ ...edit, content: d.value })} resize="vertical"
                textarea={{ style: { minHeight: '55vh', fontFamily: tokens.fontFamilyMonospace, fontSize: 12 } }} style={{ width: '100%' }} />
            </DialogContent>
            <DialogActions>
              <Button onClick={closeEditor}>Close</Button>
              <Button disabled={locked()} appearance="primary" onClick={async () => { if (edit && await act('Saved', () => post('/api/files', { op: 'write', path: edit.path, content: edit.content }))) { setEdit(null); refresh() } }}>Save</Button>
            </DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
    </Page>
  )
}
