import { Button, Icon } from '../redesign/ui';

/** A quiet invitation to a plan, placed where a paid part of a screen would be. */
export function UpgradeCard({ onUpgrade, title = 'Part of Astradia Pro', children }: { onUpgrade?: () => void; title?: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-5 rounded-[24px] border border-line bg-vellum p-5 md:flex-row md:items-center md:justify-between md:p-7">
      <div className="flex min-w-0 items-start gap-4">
        <Icon name="crown" size={26} className="mt-1 text-gold-ring" />
        <div className="flex min-w-0 flex-col gap-1.5">
          <h2 className="font-display text-[24px] leading-tight text-ink md:text-[28px]">{title}</h2>
          <p className="max-w-[58ch] text-[16px] leading-relaxed text-ink-2">{children}</p>
        </div>
      </div>
      <Button variant="quiet" onClick={onUpgrade} className="shrink-0 self-start md:self-center">
        See the plans
      </Button>
    </section>
  );
}
