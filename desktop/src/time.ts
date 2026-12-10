/** One relative format everywhere ("2 d ago"), so it reads inside a sentence; pair with `title={exact(ts)}` where the date matters. */
export const ago = (ts?: number) => {
  if (!ts) return 'never'
  const s = Date.now() / 1000 - ts
  return s < 60 ? 'just now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 86400 ? `${Math.floor(s / 3600)} h ago` : `${Math.floor(s / 86400)} d ago`
}
export const exact = (ts?: number) => (ts ? new Date(ts * 1000).toLocaleString() : undefined)
