import { useEffect, useState } from 'react';
import { totemApi, type BirthTotem } from '../utils/api';
import type { StoredBirthData } from '../utils/birthData';
import { Button, cn, Skeleton, SkeletonText } from '../redesign/ui';

interface BirthTotemCardProps {
  birthData: Pick<StoredBirthData, 'date'>;
  className?: string;
  /** Opens the Native American page, where the whole wheel is read. */
  onOpenWheel?: () => void;
}

export function BirthTotemCard({ birthData, className, onOpenWheel }: BirthTotemCardProps) {
  const [read, setRead] = useState<BirthTotem | null | 'failed'>(null);
  const { date } = birthData;

  useEffect(() => {
    let live = true;
    totemApi
      .birthTotem(date)
      .then((answer) => live && setRead(answer.totem))
      .catch(() => live && setRead('failed'));
    return () => {
      live = false;
    };
  }, [date]);

  if (read === 'failed') return null;

  return (
    <section className={cn('@container flex flex-col gap-5 rounded-[24px] border border-line bg-vellum p-5 md:p-7', className)}>
      <div className="flex flex-col gap-1">
        <h3 className="font-display text-[24px] leading-tight text-ink">Your birth totem</h3>
        {read ? (
          <p className="text-[15px] text-ink-muted">
            {read.moon} · {read.span}
          </p>
        ) : (
          <Skeleton className="h-4 w-56" />
        )}
      </div>

      {read ? (
        <>
          <div className="grid grid-cols-1 gap-3 @lg:grid-cols-3">
            <Tile label="Animal" value={read.animal} />
            <Tile label="Stone" value={read.stone} />
            <Tile label={`Clan · ${read.element}`} value={read.clan} />
          </div>
          <div className="flex flex-col gap-4">
            <p className="text-[16px] leading-relaxed text-ink">{read.nature}</p>
            <Part head="Your gifts" body={read.gifts} />
            <Part head="Your challenge" body={read.challenge} />
          </div>
          <p className="text-[13px] leading-relaxed text-ink-muted">
            In Sun Bear and Wabun Wind’s Earth Astrology, {read.spiritKeeper} is the keeper of the {read.direction.toLowerCase()}.
            {' '}<a href={read.source} className="underline">Read the published account</a>
          </p>
          {onOpenWheel && (
            <Button variant="quiet" icon="native" className="self-start" onClick={onOpenWheel}>
              Your Medicine Wheel
            </Button>
          )}
        </>
      ) : (
        <>
          <div className="grid grid-cols-1 gap-3 @lg:grid-cols-3">
            {[0, 1, 2].map((i) => <Skeleton key={i} className="h-[76px] rounded-[18px]" />)}
          </div>
          <SkeletonText lines={4} />
        </>
      )}
    </section>
  );
}

function Tile({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex min-w-0 flex-col items-start gap-1 rounded-[18px] bg-violet-wash p-4">
      <span className="text-[14px] font-semibold text-violet-ink">{label}</span>
      <span className="font-display text-[22px] leading-tight text-ink">{value}</span>
    </div>
  );
}

function Part({ head, body }: { head: string; body: string }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-[14px] font-semibold text-violet-ink">{head}</span>
      <p className="text-[15px] leading-relaxed text-ink-2">{body}</p>
    </div>
  );
}
