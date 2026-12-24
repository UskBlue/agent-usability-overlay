import { expect, mock, test } from 'claude-code/testing'

const NOW = Date.parse('2026-01-01T12:00:00Z')
const HOUR = 3_600_000
const own = { cwd: 'C:\\work', surface: 'desktop', isInteractive: true } as const

const engine = (on: any, saved: Record<string, any> = {}) => {
  const clock = mock.clock(on, { now: NOW })
  const seen = { stops: undefined as string | undefined, sent: [] as string[], aborted: [] as string[], ran: 0, saved }
  mock.env(on, { USERPROFILE: 'C:\\Users\\me' })
  on('fs.read', (_: unknown, e: any) => {
    if (!e.path.endsWith('stops.json') || seen.stops === undefined) throw new Error('no file')
    return { value: seen.stops }
  })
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
  on('prompt.submit', (_: unknown, e: any) => { seen.sent.push(e.text); return { text: e.text } })
  on('turn.start', (_: unknown, e: any) => ({ turnId: e.turnId }))
  on('turn.abort', (_: unknown, e: any) => { seen.aborted.push(e.turnId); return { value: undefined } })
  on('tool.call', () => { seen.ran++; return { result: 'ran' } as any })
  on('ui.toast', () => ({ value: undefined }))
  const stop = (over: object = {}) => {
    seen.stops = JSON.stringify({ stops: [{ chat: 'own', until: NOW + HOUR, what: 'chat', max: 25, limit: '5-hour', ...over }] })
  }
  return { clock, seen, stop, free: () => { seen.stops = '{"stops":[]}' } }
}
const begin = ($: any, turnId = 't1') => $.turn.start({ text: 'Build it', turnId })

test('at its max a chat is stopped, refuses prompts and tools, and goes on after the reset', async ($, on) => {
  const { clock, seen, stop } = engine(on)
  await $.session.start(own)
  await begin($)
  await clock.advance(7_000)
  expect(seen.aborted).toEqual([])
  stop({ until: NOW + HOUR / 6 })
  await clock.advance(7_000)
  expect(seen.aborted).toEqual(['t1'])
  const said = await $.prompt.submit({ text: 'More' } as any)
  expect(String(said.drop).includes('25% of the 5-hour limit')).toBe(true)
  const tool = await $.tool.call({ tool: 'Bash', command: 'ls', tool_use_id: 'x' } as any)
  expect([typeof tool.deny, seen.ran, seen.sent.length]).toEqual(['string', 0, 0])
  await clock.advance(HOUR / 6)
  expect(seen.sent.length).toBe(1)
  expect(seen.sent[0]!.startsWith('Go on where you stopped')).toBe(true)
  await clock.advance(60_000)
  expect(seen.sent.length).toBe(1)
})

test('a chat that rested when it was stopped does not start by itself', async ($, on) => {
  const { clock, seen, stop } = engine(on)
  await $.session.start(own)
  stop({ until: NOW + HOUR / 6 })
  await clock.advance(HOUR / 4)
  expect([seen.sent, seen.aborted]).toEqual([[], []])
})

test('a max in tokens is told as such', async ($, on) => {
  const { clock, stop } = engine(on)
  await $.session.start(own)
  stop({ max: 0, tokens: 500_000, amount: '500k tokens' })
  await clock.advance(4_000)
  expect(String((await $.prompt.submit({ text: 'a' } as any)).drop).includes('its max of 500k tokens, so')).toBe(true)
})

test('raising the max lets it go on at once', async ($, on) => {
  const { clock, seen, stop, free } = engine(on)
  await $.session.start(own)
  await begin($)
  stop()
  await clock.advance(7_000)
  free()
  await clock.advance(7_000)
  expect([seen.aborted, seen.sent.length]).toEqual([['t1'], 1])
})

test('other chats are left alone', async ($, on) => {
  const { clock, seen, stop } = engine(on)
  await $.session.start(own)
  await begin($)
  stop({ chat: 'other' })
  await clock.advance(20_000)
  await $.prompt.submit({ text: 'More' } as any)
  expect([seen.aborted, seen.sent]).toEqual([[], ['More']])
})

test('opened again after the reset it goes on, but not a day later', async ($, on) => {
  const { clock, seen } = engine(on, { 'stopped:own': { until: NOW - HOUR } })
  await $.session.start(own)
  await clock.advance(7_000)
  expect(seen.sent.length).toBe(1)
})

test('a day later it does not', async ($, on) => {
  const { clock, seen } = engine(on, { 'stopped:own': { until: NOW - 24 * HOUR } })
  await $.session.start(own)
  await clock.advance(7_000)
  expect([seen.sent.length, 'stopped:own' in seen.saved]).toEqual([0, false])
})

test('a file that is locked for a moment frees nothing, one that is gone does', async ($, on) => {
  const { clock, seen, stop } = engine(on)
  await $.session.start(own)
  stop()
  await clock.advance(4_000)
  seen.stops = undefined
  await clock.advance(6_000)
  expect(typeof (await $.prompt.submit({ text: 'a' } as any)).drop).toBe('string')
  await clock.advance(20_000)
  expect((await $.prompt.submit({ text: 'b' } as any)).text).toBe('b')
})
