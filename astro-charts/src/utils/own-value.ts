/**
 * Looks a member-supplied key up in a table, among the table's own entries only.
 *
 * A widget's symbol is text stored on the server and can be anything,
 * including the name of something every object inherits: "constructor",
 * "toString", "__proto__". `table[key]` finds those too, and hands back a
 * function or a prototype where a row was expected. This returns undefined
 * for anything the table does not itself hold.
 */
export function ownValue<T>(table: Record<string, T> | null | undefined, key: unknown): T | undefined {
  if (table == null || typeof key !== 'string') return undefined;
  return Object.prototype.hasOwnProperty.call(table, key) ? table[key] : undefined;
}
