/**
 * The letter shown in place of a profile picture.
 *
 * A friend or a friend request can arrive without a picture (pending requests
 * never carry one), and the row must still be drawn: the first letter of the
 * nick, or "?" when there is no nick to take it from.
 */
export function avatarInitial(name: string | null | undefined): string {
  return (typeof name === 'string' ? name.trim()[0] ?? '?' : '?').toUpperCase();
}
