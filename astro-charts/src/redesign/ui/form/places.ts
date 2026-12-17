export interface Place {
  id: number;
  name: string;
  latitude: number;
  longitude: number;
}

interface NominatimRow {
  place_id: number;
  name?: string;
  display_name: string;
  lat: string;
  lon: string;
  address?: { city?: string; town?: string; village?: string; municipality?: string; county?: string; state?: string; country?: string };
}

// "Town, Region, Country", or the head of the full name when the parts are missing.
function placeName(row: NominatimRow): string {
  const a = row.address;
  const town = a?.city || a?.town || a?.village || a?.municipality || row.name;
  const parts = [town, a?.state !== town ? a?.state : undefined, a?.country].filter(Boolean);
  return parts.length > 0 ? parts.join(', ') : row.display_name.split(',').slice(0, 3).join(',').trim();
}

const samePlace = (a: Place, b: Place) => a.name === b.name && Math.abs(a.latitude - b.latitude) < 0.2 && Math.abs(a.longitude - b.longitude) < 0.2;

/** OpenStreetMap's Nominatim, as the app already used it. */
export async function searchPlaces(query: string, signal: AbortSignal): Promise<Place[]> {
  const response = await fetch(`https://nominatim.openstreetmap.org/search?format=json&q=${encodeURIComponent(query)}&limit=8&addressdetails=1`, {
    headers: { 'Accept-Language': 'en' },
    signal,
  });
  if (!response.ok) throw new Error(`place search answered ${response.status}`);
  const rows: NominatimRow[] = await response.json();
  const places = rows.map((row) => ({ id: row.place_id, name: placeName(row), latitude: parseFloat(row.lat), longitude: parseFloat(row.lon) }));
  return places.filter((place, i) => !places.slice(0, i).some((earlier) => samePlace(earlier, place)));
}

/**
 * The town at a point, as "Town, Country", from the same Nominatim; null when
 * it names none there. The point is rounded to about a kilometre before it is
 * sent, and the answer is kept for the rest of the tab's life, so a member is
 * looked up once. The request names Astradia as its origin, as Nominatim asks
 * of the sites that use it.
 */
export async function townAt(latitude: number, longitude: number, signal?: AbortSignal): Promise<string | null> {
  const lat = latitude.toFixed(2);
  const lon = longitude.toFixed(2);
  const key = `astr-town:${lat},${lon}`;
  try {
    const kept = sessionStorage.getItem(key);
    if (kept !== null) return kept || null;
  } catch {
    /* storage blocked: ask */
  }
  const response = await fetch(`https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat=${lat}&lon=${lon}&zoom=10&addressdetails=1`, {
    headers: { 'Accept-Language': 'en' },
    referrerPolicy: 'origin',
    signal,
  });
  if (!response.ok) throw new Error(`place lookup answered ${response.status}`);
  const row: Partial<NominatimRow> = await response.json();
  const a = row.address;
  const town = a?.city || a?.town || a?.village || a?.municipality || a?.county || a?.state;
  const name = town ? [town, a?.country].filter(Boolean).join(', ') : null;
  try {
    sessionStorage.setItem(key, name ?? '');
  } catch {
    /* storage blocked: asked again next time */
  }
  return name;
}
