import type { SocialPrefsDoc, SocialProfile, SocialWidget } from './api';

/**
 * The document to save for a change, or null when nothing may be saved.
 *
 * Widgets, profile and Top 8 are stored as one document and saved whole, so
 * every save also carries the fields it does not change. Those come from what
 * was read from the server. Until that read has succeeded they are only
 * placeholders (starter widgets, an empty profile, an empty Top 8), and saving
 * them would replace everything the member has stored. So: not read, no save.
 */
export function prefsDocToSave(
  loaded: boolean,
  current: { widgets: SocialWidget[] | null; profile: SocialProfile; top8: string[] },
  change: { widgets?: SocialWidget[]; profile?: SocialProfile; top8?: string[] },
): SocialPrefsDoc | null {
  if (!loaded || !current.widgets) return null;
  return {
    widgets: change.widgets ?? current.widgets,
    profile: change.profile ?? current.profile,
    top8: change.top8 ?? current.top8,
  };
}
