export type Limit = { kind: string; percentUsed: number; resetsAt?: string }

export type Doing = { text: string; since: number }

export type AgentEntry = {
  name: string
  doing: string
  tokens: number
  since: number
}

/** What one Code chat leaves for the usage button. */
export type SessionEntry = {
  id: string
  folder: string
  status: 'busy' | 'waiting' | 'idle'
  waitingFor: string
  since: number
  doing: Doing[]
  agents: AgentEntry[]
  background: string[]
  limits: Limit[]
  limitsAt: number
  /** True since the version that sends what the GalleryWalk button asks. */
  takesPrompts: boolean
  /** True since the version that also sends the words of the person's own buttons. */
  takesOwn: boolean
  /** True since the version that stops a chat at the max the person set. */
  takesStops: boolean
  /** The number of the last such prompt. */
  taken: string
  /** The number of the last one that was taken but then refused. */
  failed: string
  /** Last heartbeat. */
  at: number
}
