import type { EngineInterface, Register } from 'claude-code'

import type { Limit, SessionEntry } from '../types'
import { describeTool, oneLine } from './describe'
import { isHeld, look, refusal, turnBegan, turnEnded, wrote } from './stop'

// Leaves limits and what this chat is doing in the mod's store on this PC, for the buttons,
// and sends the prompt of a button the person pressed.
const TICK_MS = 3_000
const HEARTBEAT_MS = 20_000
const FORGET_MS = 10 * 60_000
const KEY = 'session:'
/** A prompt from the buttons is taken this soon, or never. */
const PROMPT_MS = 8_000
const MOST_PROMPT = 6_000
/** A longer text is refused by the redaction, which would end the hook. */
const MOST_REDACT = 100_000

const clip = (text: string, max: number): string =>
  text.length <= max ? text : text.slice(0, Math.max(0, max - 1)) + '\u2026'

type Call = { agentId: string; text: string; since: number }

const calls = new Map<string, Call>()
let status: SessionEntry['status'] = 'idle'
let waitingFor = ''
let since = 0
let background: string[] = []
let limits: Limit[] = []
let limitsAt = 0
let ownId = ''
let lastSent = ''
let lastSentAt = 0
/** A tick that never ends, as when one call gets no answer, no longer holds up the next after this. */
const STUCK_MS = 15_000
let running = 0
let runs = 0
let runAt = 0
let timers = 0
let endedId = ''
/** The number of the last prompt that Claude Code did not take after all. */
let failed = ''
let cleanedAt = 0
/** The number of the last prompt taken, which tells the button it arrived. */
let taken = ''

async function ownEntry($: EngineInterface, now: number): Promise<SessionEntry> {
  const cwd = await $.session.cwd()
  const agents = (await $.agent.list().catch(() => [])).filter(
    a => a.status === 'running' || a.status === 'waiting' || a.status === 'pending',
  )
  const own = [...calls.values()]
  return {
    id: ownId,
    folder: cwd.split(/[\\/]/).filter(Boolean).pop() ?? cwd,
    status,
    waitingFor,
    since,
    doing: own
      .filter(c => c.agentId === '')
      .slice(-4)
      .map(({ text, since }) => ({ text, since })),
    agents: agents.slice(0, 12).map(a => {
      const call = own.filter(c => c.agentId === a.id).pop()
      const label = oneLine(a.label)
      return {
        name: clip(oneLine(a.description) || a.type, 60),
        doing:
          call?.text ??
          (label !== '' && label !== oneLine(a.description)
            ? clip(label, 120)
            : 'Thinking or writing'),
        tokens: a.tokenCount,
        since: a.startTime,
      }
    }),
    background: background.slice(0, 8),
    limits,
    limitsAt,
    takesPrompts: true,
    takesOwn: true,
    takesStops: true,
    taken,
    failed,
    at: now,
  }
}

/** The prompt a press on a button left for this chat, or undefined. */
async function promptFor($: EngineInterface, id: string, now: number): Promise<string | undefined> {
  const home = await $.env.get('USERPROFILE')
  if (home === undefined) return undefined
  try {
    const row = JSON.parse(await $.fs.read(`${home}\\.claude\\usage-button\\request.json`))
    if (row?.chat !== id || typeof row.number !== 'string' || row.number === taken) return undefined
    const age = now - row.at
    if (!(age > -2_000 && age < PROMPT_MS)) return undefined
    if (typeof row.text !== 'string' || row.text.trim() === '') return undefined
    // The person's own buttons send their words as they are.
    if (row.kind !== 'own' && !row.text.startsWith('GalleryWalk: ')) return undefined
    if (row.text.length > MOST_PROMPT) return undefined
    // Taken by this chat in another program, or before the mod was loaded again.
    const kept = (await $.store.get(KEY + id).catch(() => undefined)) as SessionEntry | undefined
    if (kept?.taken === row.number || row.number === taken) return undefined
    taken = row.number
    return row.text
  } catch {
    return undefined // No press: there is no file.
  }
}

async function tick($: EngineInterface): Promise<void> {
  const now = await $.clock.now()
  if (running !== 0 && now - runAt < STUCK_MS) return
  const run = ++runs
  running = run
  runAt = now
  const takenBefore = taken
  let isTold = false
  try {
    const id = await $.session.id()
    if (id === endedId || running !== run) return
    if (ownId !== '' && ownId !== id) await $.store.delete(KEY + ownId)
    ownId = id
    if (since === 0) since = now

    await look($, id, now).catch(() => undefined)
    // One that is stopped takes no press: the button then says so.
    const prompt = isHeld(now) ? undefined : await promptFor($, id, now)
    const own = await ownEntry($, now)
    // Token counts and the heartbeat move all the time: on their own they
    // are written only once per heartbeat.
    const sent = JSON.stringify({
      ...own,
      at: 0,
      agents: own.agents.map(a => ({ ...a, tokens: 0 })),
    })
    if (running !== run || id === endedId) return
    if (sent !== lastSent || now - lastSentAt >= HEARTBEAT_MS) {
      await $.store.set(KEY + id, own)
      lastSent = sent
      lastSentAt = now
    }
    if (running !== run) return
    isTold = true
    // Told first, sent second: the button must never think it failed and start another.
    if (prompt !== undefined) {
      const number = taken
      // The person pressed a button for these words, so Claude reads them as theirs, without the lines that tell which mod they came through.
      void $.prompt.submit({ text: prompt, asUser: true })
        .then(said => {
          if (said?.drop !== undefined) throw new Error('dropped')
        })
        .catch(async () => {
          failed = number // The button says so, and keeps the words.
          // Written at once: the button looks only once more, and a tick that still runs would hold it up.
          if (id !== endedId) await $.store.set(KEY + id, { ...own, failed })
        })
        .catch(() => undefined) // The next tick tells it.
    }

    // Only tidying up, so not on every tick.
    if (now - cleanedAt < HEARTBEAT_MS) return
    cleanedAt = now
    for (const key of await $.store.keys()) {
      if (!key.startsWith(KEY) || key === KEY + id) continue
      const entry = (await $.store.get(key)) as SessionEntry | undefined
      if (entry !== undefined && now - entry.at > FORGET_MS) await $.store.delete(key)
    }
  } finally {
    // Not written down, so not sent either: the next tick takes the press again.
    if (running === run) {
      if (!isTold) taken = takenBefore
      running = 0
    }
  }
}

// A missed refresh is made up by the next one.
function refresh($: EngineInterface): void {
  void tick($).catch(() => undefined)
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    endedId = ''
    // First, so nothing that fails below can stop it. A chat can start more than once: only the newest timer counts.
    const mine = ++timers
    $.clock.every(TICK_MS, () => {
      if (mine === timers) refresh($)
    })
    const now = await $.clock.now()
    since = now
    try {
      const usage = await $.session.usage()
      if (usage.rateLimits.length > 0) {
        limits = [...usage.rateLimits]
        limitsAt = now
      }
      const state = (await $.session.info()).state
      if (state !== undefined) {
        status = state.status
        waitingFor = state.waitingFor ?? ''
      }
    } catch {
      // Told again as soon as something happens.
    }
    refresh($)
    return next(e)
  })

  on('session.end', async ($, e, next) => {
    endedId = e.sessionId
    await $.store.delete(KEY + e.sessionId)
    return next(e)
  })

  on('session.state', async ($, e, next) => {
    if (e.status !== status) since = await $.clock.now()
    status = e.status
    waitingFor = e.waitingFor ?? ''
    refresh($)
    return next(e)
  })

  on('session.measure', async ($, e, next) => {
    if (e.rateLimits.length > 0) {
      limits = [...e.rateLimits]
      limitsAt = await $.clock.now()
    }
    refresh($)
    return next(e)
  })

  on('turn.start', async ($, e, next) => {
    if (e.agentId === undefined) turnBegan(e.turnId)
    return next(e)
  })

  on('turn.complete', async ($, e, next) => {
    if (e.agentId === undefined) turnEnded(e.turnId)
    return next(e)
  })

  on('prompt.submit', async ($, e, next) => {
    const now = await $.clock.now()
    const id = await $.session.id()
    await look($, id, now).catch(() => undefined)
    const why = refusal(now)
    if (why !== undefined) return { drop: why }
    await wrote($, id).catch(() => undefined)
    return next(e)
  })

  on('tool.call', async ($, e, next) => {
    const why = refusal(await $.clock.now())
    if (why !== undefined) return { deny: why }
    const args = e as unknown as Readonly<Record<string, unknown>>
    const text = clip(await $.session.redact(clip(describeTool(String(e.tool), args), MOST_REDACT)), 160)
    calls.set(e.tool_use_id, {
      agentId: e.agentId ?? '',
      text,
      since: await $.clock.now(),
    })
    refresh($)
    try {
      const ran = await next(e)
      if (args.run_in_background === true && /^(Bash|PowerShell)$/.test(String(e.tool)))
        background = [...background, text.replace(/^Running: /, '')]
      return ran
    } finally {
      calls.delete(e.tool_use_id)
    }
  })

  // The engine's own list of background work, which also drops what has ended.
  on('classic.Stop', async ($, e, next) => {
    background = await Promise.all(
      (e.background_tasks ?? [])
        .filter(t => t.type !== 'subagent')
        .map(async t =>
          clip(await $.session.redact(clip(oneLine(t.description || t.command || t.type), MOST_REDACT)), 160),
        ),
    )
    refresh($)
    return next(e)
  })
}
