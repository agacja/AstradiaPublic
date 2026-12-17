// Where the member is now, read on their astro map: the data of Your day's
// place widget. The position comes from the device, is rounded to about a
// kilometre and stays in the page: the reading is the map's own, run here, and
// only the town's name is looked up elsewhere.
import { useEffect, useMemo, useRef, useState } from 'react';
import { townAt } from '../../redesign/ui';
import { calculateAstrocartography, type Sky } from '../../utils/astrocartography';
import { readPlaceNow, type PlaceNow } from '../../utils/astromap-here';
import { astroMapApi } from '../../utils/api';
import { birthDateUTC, type StoredBirthData } from '../../utils/birthData';
import { focusMapOn } from '../../utils/map-focus';

export interface Position {
  latitude: number;
  longitude: number;
}

export type Here =
  /** Waiting for the device's position, and the first time for the member's yes. */
  | { state: 'locating' }
  /** Location is turned off for this site. */
  | { state: 'off' }
  /** The device could not tell where it is. */
  | { state: 'lost' }
  /** Where is known; its reading is on the way, or it did not come. */
  | { state: 'reading' | 'failed'; at: Position; town: string | null }
  | { state: 'read'; at: Position; town: string | null; place: PlaceNow };

type Located = Position | 'off' | 'lost';
type Answer = { state: 'came'; value: unknown } | { state: 'failed'; attempt: number };

/** About a kilometre: finer than any line is known, and all a reading needs. */
const rounded = (degrees: number) => Math.round(degrees * 100) / 100;

/** Where the widget last read, for the map to open on when the widget is followed. */
let lastRead: { at: Position; town: string | null } | null = null;

/** Asks the Astro Map to open on where the member is, when the widget knows it. */
export function openMapHere(): void {
  if (lastRead) focusMapOn({ ...lastRead.at, name: lastRead.town });
}

function locate(): Promise<Located> {
  return new Promise((resolve) => {
    if (!('geolocation' in navigator)) {
      resolve('lost');
      return;
    }
    navigator.geolocation.getCurrentPosition(
      ({ coords }) => resolve({ latitude: rounded(coords.latitude), longitude: rounded(coords.longitude) }),
      (error) => resolve(error.code === error.PERMISSION_DENIED ? 'off' : 'lost'),
      // A position up to ten minutes old will do: a line's zone is hundreds of kilometres wide.
      { enableHighAccuracy: false, maximumAge: 10 * 60_000, timeout: 20_000 },
    );
  });
}

/**
 * Where the member is, read on their astro map. The position is asked for as
 * soon as the widget shows, which is when the browser asks the member the
 * first time; turning location on later reads the place at once. The server's
 * answer for the map is asked for once there is a place to read and the page's
 * own readings are done (`serverFree`): the server has few slots for readings
 * and turns away a page that asks for many at once.
 */
export function useHere(birth: StoredBirthData, serverFree: boolean): { here: Here; retry: () => void } {
  const [located, setLocated] = useState<Located | null>(null);
  const [named, setNamed] = useState<{ key: string; town: string | null } | null>(null);
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [attempt, setAttempt] = useState(0);
  const locatedRef = useRef(located);
  const came = useRef(false);

  // The sky the member's map is drawn from, as the Astro Map draws it.
  const sky = useMemo<Sky | null>(() => {
    try {
      return calculateAstrocartography(birthDateUTC(birth), birth.latitude, birth.longitude).sky;
    } catch {
      return null;
    }
  }, [birth]);

  useEffect(() => {
    locatedRef.current = located;
  }, [located]);

  useEffect(() => {
    let live = true;
    locate().then((found) => {
      if (live) setLocated(found);
    });
    return () => {
      live = false;
    };
  }, [attempt]);

  // Location turned on later, in the browser's own settings: read the place at once.
  useEffect(() => {
    let status: PermissionStatus | null = null;
    let live = true;
    const changed = () => {
      const now = locatedRef.current;
      if (status?.state === 'granted' && (now === 'off' || now === 'lost')) {
        setLocated(null);
        setAttempt((n) => n + 1);
      }
    };
    navigator.permissions
      ?.query({ name: 'geolocation' })
      .then((found) => {
        if (!live) return;
        status = found;
        found.addEventListener('change', changed);
      })
      .catch(() => {
        /* no Permissions API here: the next visit reads it */
      });
    return () => {
      live = false;
      status?.removeEventListener('change', changed);
    };
  }, []);

  const at = typeof located === 'object' && located !== null ? located : null;
  const latitude = at?.latitude;
  const longitude = at?.longitude;
  const key = at ? `${at.latitude},${at.longitude}` : null;

  useEffect(() => {
    if (latitude === undefined || longitude === undefined) return;
    const controller = new AbortController();
    const asked = `${latitude},${longitude}`;
    townAt(latitude, longitude, controller.signal)
      .then((town) => setNamed({ key: asked, town }))
      .catch(() => {
        /* no name: the widget shows the coordinates */
      });
    return () => controller.abort();
  }, [latitude, longitude]);
  const town = named && named.key === key ? named.town : null;

  // The member's map, read from their chart: asked for once, when there is a place to read.
  const placeKnown = at !== null;
  useEffect(() => {
    if (!serverFree || !placeKnown || came.current) return;
    let live = true;
    const asked = attempt;
    astroMapApi
      .readings()
      .then((value) => {
        if (!live) return;
        came.current = true;
        setAnswer({ state: 'came', value });
      })
      .catch(() => {
        if (live) setAnswer({ state: 'failed', attempt: asked });
      });
    return () => {
      live = false;
    };
  }, [serverFree, placeKnown, attempt]);

  const reply = answer?.state === 'came' ? answer : null;
  const place = useMemo(() => (sky && at && reply ? readPlaceNow(sky, reply.value, at.latitude, at.longitude) : null), [sky, at, reply]);

  useEffect(() => {
    if (at && place) lastRead = { at, town };
  }, [at, place, town]);

  const retry = () => {
    if (located === 'off' || located === 'lost') setLocated(null);
    setAttempt((n) => n + 1);
  };

  let here: Here;
  if (located === null) here = { state: 'locating' };
  else if (located === 'off' || located === 'lost') here = { state: located };
  else if (place) here = { state: 'read', at: located, town, place };
  else {
    const failed = !sky || (answer?.state === 'failed' && answer.attempt === attempt);
    here = { state: failed ? 'failed' : 'reading', at: located, town };
  }
  return { here, retry };
}
