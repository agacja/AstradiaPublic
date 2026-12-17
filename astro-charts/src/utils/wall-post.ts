/**
 * What a member is told when a comment could not be posted on a friend's wall.
 *
 * The server refuses a post for three reasons of the member's own making, and
 * says which: too many comments on this wall within the hour
 * (WALL_RATE_LIMITED), too many comments by this member stored on this wall
 * (WALL_FULL), and the two no longer being friends (403). Each gets its own
 * sentence. Anything else keeps the general one.
 *
 * `canDeleteOwn` says whether the page offers a way to delete one's own
 * comments on that wall; only then is the member told to delete one.
 */
export function wallPostFailureText(
  failure: { status?: number; code?: string } | null | undefined,
  canDeleteOwn: boolean,
): string {
  if (failure?.code === 'WALL_RATE_LIMITED') return "You're posting too fast here. Try again later.";
  if (failure?.code === 'WALL_FULL') {
    return canDeleteOwn
      ? "You've reached the limit of comments on this wall. Delete an old one to post again."
      : "You've reached the limit of comments on this wall.";
  }
  if (failure?.status === 403) return "You can only post on a friend's wall.";
  return 'Could not post — social service offline.';
}

/**
 * The picture drawn beside a wall comment.
 *
 * The social service sends a wall's pictures once per author, in the page's
 * `pictures` map, when asked to; a service older than that sends no map but
 * the picture on every comment. Either is read here. An author with no
 * picture gets undefined, and with it the letter placeholder. Only the map's
 * own entries count: an author id that happens to name something every
 * object has ("constructor") is not a picture.
 */
export function wallPicture(
  page: { pictures?: Record<string, string> | null },
  comment: { authorId: string; authorAvatar?: string | null },
): string | undefined {
  if (page.pictures) {
    return Object.prototype.hasOwnProperty.call(page.pictures, comment.authorId)
      ? page.pictures[comment.authorId]
      : undefined;
  }
  return comment.authorAvatar ?? undefined;
}
