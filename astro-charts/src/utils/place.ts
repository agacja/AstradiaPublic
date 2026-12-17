/**
 * Where the member is, rounded to a tenth of a degree, only if they have
 * already allowed it: a page that calls this never asks. Used for the hours of
 * the day.
 */
export async function placeIfAllowed(): Promise<{ latitude: number; longitude: number } | null> {
  try {
    const status = await navigator.permissions?.query({ name: 'geolocation' as PermissionName });
    if (status?.state !== 'granted') return null;
    return await new Promise((resolve) =>
      navigator.geolocation.getCurrentPosition(
        (p) => resolve({ latitude: Math.round(p.coords.latitude * 10) / 10, longitude: Math.round(p.coords.longitude * 10) / 10 }),
        () => resolve(null),
        { maximumAge: 3_600_000, timeout: 5000 },
      ),
    );
  } catch {
    return null;
  }
}
