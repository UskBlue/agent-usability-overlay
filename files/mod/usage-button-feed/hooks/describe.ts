/** Plain words for a tool call, from its name and arguments. */
export const describeTool = (
  tool: string,
  args: Readonly<Record<string, unknown>>,
): string => {
  const str = (key: string): string => {
    const value = args[key]
    return typeof value === 'string' ? oneLine(value) : ''
  }
  const file = (key: string): string =>
    str(key).split(/[\\/]/).filter(Boolean).pop() ?? 'a file'
  const withDetail = (verb: string, detail: string): string =>
    detail === '' ? verb : `${verb}: ${detail}`

  switch (tool) {
    case 'Bash':
    case 'PowerShell':
      return withDetail('Running', str('description') || str('command'))
    case 'Read':
      return `Reading ${file('file_path')}`
    case 'Edit':
      return `Editing ${file('file_path')}`
    case 'Write':
      return `Writing ${file('file_path')}`
    case 'NotebookEdit':
      return `Editing ${file('notebook_path')}`
    case 'Grep':
      return withDetail('Searching files for', str('pattern'))
    case 'Glob':
      return withDetail('Finding files', str('pattern'))
    case 'WebSearch':
      return withDetail('Searching the web', str('query'))
    case 'WebFetch':
      return withDetail('Reading a web page', str('url').split(/[?#]/)[0] ?? '')
    case 'Agent':
    case 'Task':
      return withDetail('Running an agent', str('description'))
    case 'Skill':
      return withDetail('Using skill', str('skill'))
    case 'AskUserQuestion':
      return 'Asking you a question'
  }
  const mcp = /^mcp__(.+?)__(.+)$/.exec(tool)
  if (mcp !== null) {
    const server = /^[0-9a-f-]{36}$/.test(mcp[1] ?? '') ? 'a connector' : mcp[1]
    return `Using ${server}: ${(mcp[2] ?? '').replace(/_/g, ' ')}`
  }
  return `Using ${tool}`
}

export const oneLine = (text: string): string =>
  text
    .replace(/[\u0000-\u001f\u007f]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
