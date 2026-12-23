import { expect, mock, test } from 'claude-code/testing'

const NOW = Date.parse('2026-01-01T12:00:00Z')

test('a chat leaves its limits, state and current step, and no prompt', async ($, on) => {
  const clock = mock.clock(on, { now: NOW })
  const saved: Record<string, any> = { 'session:gone': { id: 'gone', at: NOW - 3_600_000 } }
  mock.env(on, {})
  on('store.set', (_: unknown, e: any) => { saved[e.key] = e.value; return { value: undefined } })
  on('store.get', (_: unknown, e: any) => ({ value: saved[e.key] }))
  on('store.keys', () => ({ value: Object.keys(saved) }))
  on('store.delete', (_: unknown, e: any) => { delete saved[e.key]; return { value: undefined } })
  on('session.start', (_: unknown, e: any) => ({ cwd: e.cwd }))
  on('session.id', () => ({ value: 'own' }))
  on('session.cwd', () => ({ value: 'C:\\work' }))
  on('session.info', () => ({ value: { transcriptPath: '', state: { status: 'busy' } } }))
  on('session.redact', (_: unknown, e: any) => ({ value: e.text ?? e }))
  on('agent.list', () => ({ value: [] }))
  on('session.usage', () => ({
    value: { startedAt: NOW, context: { window: 1, tokens: 0, percent: 0 }, rateLimits: [{ kind: 'five_hour', percentUsed: 23, resetsAt: '2026-01-01T14:00:00Z' }] },
  }))
  await $.session.start({ cwd: 'C:\\work', surface: 'desktop', isInteractive: true })
  await clock.advance(4000)
  const own = saved['session:own']
  expect(own.status).toBe('busy')
  expect(own.limits[0].percentUsed).toBe(23)
  expect(own.limitsAt).toBe(NOW)
  expect('task' in own).toBe(false)
  expect(saved['session:gone']).toBe(undefined)
})

test('a press is sent once, and only when fresh and for this chat', async ($, on) => {
  const clock = mock.clock(on, { now: NOW })
  const saved: Record<string, any> = {}
  let request: Record<string, unknown> = {}
  const sent: string[] = []
  mock.env(on, { USERPROFILE: 'C:\\Users\\me' })
  on('fs.read', (_: unknown, e: any) => ({
    value: e.path === 'C:\\Users\\me\\.claude\\usage-button\\request.json' ? JSON.stringify(request) : '',
  }))
  on('store.set', (_: unknown, e: any) => { saved[e.key] = e.value; return { value: undefined } })
  on('store.get', (_: unknown, e: any) => ({ value: saved[e.key] }))
  on('store.keys', () => ({ value: Object.keys(saved) }))
  on('store.delete', (_: unknown, e: any) => { delete saved[e.key]; return { value: undefined } })
  on('session.start', (_: unknown, e: any) => ({ cwd: e.cwd }))
  on('session.id', () => ({ value: 'own' }))
  on('session.cwd', () => ({ value: 'C:\\work' }))
  on('session.info', () => ({ value: { transcriptPath: '' } }))
  on('session.redact', (_: unknown, e: any) => ({ value: e.text ?? e }))
  on('agent.list', () => ({ value: [] }))
  on('session.usage', () => ({ value: { startedAt: NOW, context: { window: 1, tokens: 0, percent: 0 }, rateLimits: [] } }))
  on('prompt.submit', (_: unknown, e: any) => { sent.push(e.text); return { text: e.text } })
  await $.session.start({ cwd: 'C:\\work', surface: 'desktop', isInteractive: true })
  const press = async (over: object, wait = 6_500) => {
    request = { number: Math.random().toString(), chat: 'own', at: clock.now(), text: 'GalleryWalk: 50 ideas', ...over }
    await clock.advance(wait)
  }
  await press({ chat: 'other' })
  await press({ at: clock.now() - 9_000 })
  await press({ text: 'Do something else' })
  expect(sent).toEqual([])
  await press({}, 20_000)
  expect(saved['session:own'].taken).toBe(request.number)
  await press({ kind: 'own', text: 'Explain that' }, 20_000)
  await press({ kind: 'own', text: ' ' })
  expect(sent).toEqual(['GalleryWalk: 50 ideas', 'Explain that'])
})
