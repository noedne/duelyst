// Copying game states, which happens on every step.

/**
 * What structuredClone does, for plain data only, and faster. Something found in two places is copied
 * once and stays shared: a stored event and the queue can hold the same action, and changes to it must show in both.
 */
export function copyData<T>(value: T): T { return copyInto(value, new Map()) as T; }

function copyInto(value: unknown, copies: Map<object, object>): unknown {
  if (typeof value === 'function') throw new Error('Game states are plain data');
  if (typeof value !== 'object' || value === null) return value;
  const known = copies.get(value);
  if (known) return known;
  if (Array.isArray(value)) {
    const list: unknown[] = [];
    copies.set(value, list);
    for (const item of value) list.push(copyInto(item, copies));
    return list;
  }
  const copy: Record<string, unknown> = {};
  copies.set(value, copy);
  for (const key in value) copy[key] = copyInto((value as Record<string, unknown>)[key], copies);
  return copy;
}
