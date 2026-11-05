/**
 * 主机顺序就是 hosts 数组顺序。「全部服务器」直接重排这个数组。
 * 分组（或其它子集）里拖拽时，只在这些主机当前占据的槽位之间换位，
 * 其余主机留在原位，这样「全部服务器」里其它分组不会被挤走。
 *
 * 落点规则：被拖主机的最终下标等于目标主机原来的下标。
 */
export function reorderVisibleHosts<T extends { id: string }>(
  all: readonly T[],
  visibleIds: readonly string[],
  fromId: string,
  toId: string
): T[] {
  if (fromId === toId) return all.slice()

  const byId = new Map(all.map(item => [item.id, item]))
  const visible: string[] = []
  const seen = new Set<string>()
  for (const id of visibleIds) {
    if (seen.has(id) || !byId.has(id)) continue
    seen.add(id)
    visible.push(id)
  }

  const toIndex = visible.indexOf(toId)
  if (!seen.has(fromId) || toIndex < 0) return all.slice()

  const nextVisible = visible.filter(id => id !== fromId)
  nextVisible.splice(toIndex, 0, fromId)

  let cursor = 0
  return all.map(item => {
    if (!seen.has(item.id)) return item
    const id = nextVisible[cursor++]
    return byId.get(id) ?? item
  })
}
