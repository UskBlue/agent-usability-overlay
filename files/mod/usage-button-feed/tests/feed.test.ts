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
  const asked: unknown[] = []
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
  on('prompt.submit', (_: unknown, e: any) => { sent.push(e.text); asked.push(e.origin?.asUser); return { text: e.text } })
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
  expect(asked).toEqual([true, true])
})

/** A chat with the calls it makes counted, and a store that can refuse to write. */
const counted = (on: any, saved: Record<string, any>, over: Record<string, any> = {}) => {
  const seen = { calls: {} as Record<string, number>, sent: [] as string[], fails: 0, request: {} as object }
  const clock = mock.clock(on, { now: NOW })
  const count = (name: string) => { seen.calls[name] = (seen.calls[name] ?? 0) + 1 }
  mock.env(on, { USERPROFILE: 'C:\\Users\\me' })
  on('fs.read', () => { count('fs.read'); return { value: JSON.stringify(seen.request) } })
  on('store.set', (_: unknown, e: any) => {
    count('store.set')
    if (seen.fails > 0) { seen.fails--; throw new Error('locked') }
    saved[e.key] = e.value
    return { value: undefined }
  })
  on('store.get', (_: unknown, e: any) => { count('store.get'); return { value: saved[e.key] } })
  on('store.keys', () => { count('store.keys'); return { value: Object.keys(saved) } })
  on('store.delete', (_: unknown, e: any) => { delete saved[e.key]; return { value: undefined } })
  on('session.start', (_: unknown, e: any) => ({ cwd: e.cwd }))
  on('session.id', () => ({ value: 'own' }))
  on('session.cwd', () => ({ value: 'C:\\work' }))
  on('session.info', () => ({ value: { transcriptPath: '' } }))
  on('session.redact', (_: unknown, e: any) => {
    if ((e.text ?? e).length > 100_000) throw new Error('too long')
    return { value: e.text ?? e }
  })
  on('agent.list', over['agent.list'] ?? (() => ({ value: [] })))
  on('session.usage', over['session.usage'] ?? (() => ({ value: { startedAt: NOW, context: { window: 1, tokens: 0, percent: 0 }, rateLimits: [] } })))
  on('prompt.submit', over['prompt.submit'] ?? ((_: unknown, e: any) => { seen.sent.push(e.text); return { text: e.text } }))
  return { clock, seen }
}

test('a press is not lost when the store is locked for a moment', async ($, on) => {
  const saved: Record<string, any> = {}
  const { clock, seen } = counted(on, saved)
  await $.session.start({ cwd: 'C:\\work', surface: 'desktop', isInteractive: true })
  await clock.advance(4_000)
  seen.fails = 1
  seen.request = { number: 'n1', chat: 'own', kind: 'own', at: clock.now(), text: 'Explain that' }
  await clock.advance(20_000)
  expect([seen.sent, saved['session:own'].taken]).toEqual([['Explain that'], 'n1'])
})

test('ten open chats: the others are looked at once per heartbeat', async ($, on) => {
  const saved: Record<string, any> = {}
  for (let n = 0; n < 9; n++) saved[`session:${n}`] = { id: String(n), at: NOW + 60_000 }
  const { clock, seen } = counted(on, saved)
  await $.session.start({ cwd: 'C:\\work', surface: 'desktop', isInteractive: true })
  for (let n = 0; n < 20; n++) await clock.advance(3_000)
  expect(seen.calls['store.get']! <= 4 * 9).toBe(true)
})

test('a very long command still shows as a step', async ($, on) => {
  const saved: Record<string, any> = {}
  const { clock } = counted(on, saved)
  let shown = ''
  on('tool.call', async () => {
    await clock.advance(4_000)
    shown = saved['session:own'].doing[0]?.text ?? ''
    return { result: 'ran' } as any
  })
  await $.session.start({ cwd: 'C:\\work', surface: 'desktop', isInteractive: true })
  await $.tool.call({ tool: 'Bash', command: 'x'.repeat(150_000), tool_use_id: 't1' } as any)
  expect(shown.length).toBe(160)
})

const own = { cwd: 'C:\\work', surface: 'desktop', isInteractive: true } as const

test('one call that never answers does not stop the mod for good', async ($, on) => {
  let hangs = 0
  const { clock, seen } = counted(on, {}, { 'agent.list': () => (hangs-- > 0 ? new Promise<any>(() => undefined) : { value: [] }) })
  await $.session.start(own)
  await clock.advance(4_000)
  hangs = 1
  await clock.advance(24_000)
  seen.request = { number: 'n1', chat: 'own', kind: 'own', at: clock.now(), text: 'Explain that' }
  await clock.advance(9_000)
  expect(seen.sent).toEqual(['Explain that'])
})

test('an error at the start of a chat does not stop the mod', async ($, on) => {
  const saved: Record<string, any> = {}
  const fail = () => { throw new Error('not yet') }
  const { clock } = counted(on, saved, { 'session.usage': fail, 'agent.list': fail })
  await $.session.start(own)
  await clock.advance(7_000)
  expect(saved['session:own']?.id).toBe('own')
})

test('a refused prompt is told, also when Claude Code only says that it was dropped', async ($, on) => {
  const saved: Record<string, any> = {}
  let isThrown = true
  const { clock, seen } = counted(on, saved, {
    'prompt.submit': () => { if (isThrown) throw new Error('dropped'); return { drop: 'not now' } },
  })
  await $.session.start(own)
  for (const number of ['n1', 'n2']) {
    seen.request = { number, chat: 'own', kind: 'own', at: clock.now(), text: 'Explain that' }
    await clock.advance(9_000)
    expect([saved['session:own'].taken, saved['session:own'].failed]).toEqual([number, number])
    isThrown = false
  }
})

test('a prompt that this chat took in another program is not sent again', async ($, on) => {
  const saved: Record<string, any> = {}
  const { clock, seen } = counted(on, saved)
  await $.session.start(own)
  await clock.advance(4_000)
  saved['session:own'] = { ...saved['session:own'], taken: 'n1' }
  seen.request = { number: 'n1', chat: 'own', kind: 'own', at: clock.now(), text: 'Explain that' }
  await clock.advance(6_000)
  expect(seen.sent).toEqual([])
})

test('a chat that starts again and again looks no more often', async ($, on) => {
  const { clock, seen } = counted(on, {})
  for (let n = 0; n < 5; n++) await $.session.start(own)
  seen.calls = {}
  await clock.advance(30_000)
  expect(seen.calls['fs.read']! <= 22).toBe(true) // Two files at each look: presses and stops.
})
