import type { EngineInterface } from 'claude-code'

// The overlay writes down which chats have used the max the person set for them. Such a chat is stopped
// here: its turn ends, its helpers get no more tools, and new prompts are refused. A turn that was cut
// off goes on by itself after the reset, or as soon as the max is raised.
type Stop = { chat: string; until: number; what: string; max: number; limit: string; amount?: string }
type Cut = { until: number }

const CUT = 'stopped:'
/** Later than this after the reset nobody expects it to go on by itself any more. */
const LATE_MS = 6 * 3_600_000
/** The file can be locked for a moment. After so many failed looks it is gone, and nothing is held. */
const MOST_FAILS = 5

let held: Stop | undefined
let fails = 0
let turnId = ''
let cut: Cut | undefined
let isKnown = false
let isLooking = false

export const isHeld = (now: number): boolean => held !== undefined && held.until > now

const words = (s: Stop): string => {
  const at = new Date(s.until)
  const two = (n: number): string => String(n).padStart(2, '0')
  return `This ${s.what === 'project' ? 'project' : 'chat'} has used its max of ${s.amount ?? `${s.max}% of the ${s.limit} limit`}, so it is stopped until ${two(at.getHours())}:${two(at.getMinutes())}. To go on now, raise the max or turn it off in the overlay's Usage menu.`
}

/** Why a prompt or a tool is refused now, or undefined. */
export const refusal = (now: number): string | undefined =>
  held !== undefined && held.until > now ? words(held) : undefined

export const turnBegan = (id: string): void => { turnId = id }
export const turnEnded = (id: string): void => { if (turnId === id) turnId = '' }

async function read($: EngineInterface, id: string): Promise<void> {
  const home = await $.env.get('USERPROFILE')
  if (home === undefined) return
  try {
    const all = JSON.parse(await $.fs.read(`${home}\\.claude\\usage-button\\stops.json`))?.stops
    if (!Array.isArray(all)) throw new Error('odd')
    const own = all.find(s => s?.chat === id)
    held = typeof own?.until === 'number' ? own : undefined
    fails = 0
  } catch {
    if (++fails >= MOST_FAILS) held = undefined
  }
}

/** On every tick, and before a prompt. */
export async function look($: EngineInterface, id: string, now: number): Promise<void> {
  await read($, id)
  if (isLooking) return
  isLooking = true
  try {
    const key = CUT + id
    if (!isKnown) {
      cut = (await $.store.get(key)) as Cut | undefined
      isKnown = true
    }
    if (held !== undefined && held.until > now) {
      const running = turnId
      if (running !== '') {
        // Written down first: a chat that is closed now still goes on once it is opened again.
        cut = { until: held.until }
        await $.store.set(key, cut)
        const why = words(held)
        await $.turn.abort({ turnId: running })
        turnEnded(running)
        void Promise.resolve($.ui.toast(why)).catch(() => undefined)
      } else if (cut !== undefined && cut.until !== held.until) {
        cut = { until: held.until }
        await $.store.set(key, cut)
      }
      return
    }
    if (cut === undefined) return
    const was = cut
    cut = undefined
    await $.store.delete(key)
    // The person went on already, or it is too long ago.
    if (turnId !== '' || now - was.until > LATE_MS) return
    void $.prompt.submit({ text: 'Go on where you stopped. This chat was paused at the max I set for it, and may use my limit again now.' }).catch(() => undefined)
  } finally {
    isLooking = false
  }
}

/** The person wrote something themselves: then it does not also go on by itself. */
export async function wrote($: EngineInterface, id: string): Promise<void> {
  if (cut === undefined) return
  cut = undefined
  await $.store.delete(CUT + id)
}
