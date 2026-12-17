import { useEffect, useState } from 'react';
import { dateKey } from '../utils/wellbeing';

/** Follow the local calendar through midnight, travel, and a suspended tab. */
export function useLocalDay() {
  const [day, setDay] = useState(() => dateKey());
  useEffect(() => {
    let timer: number;
    const sync = () => {
      const now = new Date();
      setDay(dateKey(now));
      const next = new Date(now);
      next.setHours(24, 0, 0, 0);
      window.clearTimeout(timer);
      timer = window.setTimeout(sync, Math.min(60_000, next.getTime() - now.getTime()));
    };
    sync();
    window.addEventListener('focus', sync);
    document.addEventListener('visibilitychange', sync);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener('focus', sync);
      document.removeEventListener('visibilitychange', sync);
    };
  }, []);
  return day;
}
