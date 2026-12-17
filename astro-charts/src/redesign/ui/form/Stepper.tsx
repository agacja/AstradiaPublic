import { useLayoutEffect, useRef, type FormEvent, type ReactNode } from 'react';
import { Button } from '../Button';
import { cn } from '../cn';
import { gsap, reducedMotion } from '../motion';

export interface StepDef {
  id: string;
  /** The question this step asks, in the member's words. */
  title: string;
  description?: ReactNode;
  content: ReactNode;
  /** Shown under the step when Continue was refused. */
  error?: string;
}

/**
 * A long form, one question at a time. The progress segments show where you
 * are; Back never loses what was entered; Continue checks only this step.
 */
export function Stepper({
  steps,
  index,
  onBack,
  onContinue,
  finishLabel,
  busy,
  busyLabel,
  className,
  aside,
}: {
  steps: StepDef[];
  index: number;
  onBack: () => void;
  /** Called on Continue (and on Enter). Validate, then advance or finish. */
  onContinue: () => void;
  finishLabel: string;
  busy?: boolean;
  busyLabel?: string;
  className?: string;
  /** Something that stays beside the steps on wide screens (a live summary). */
  aside?: ReactNode;
}) {
  const body = useRef<HTMLDivElement>(null);
  const previous = useRef(index);
  const step = steps[index];
  const last = index === steps.length - 1;

  useLayoutEffect(() => {
    const direction = index >= previous.current ? 1 : -1;
    const changed = index !== previous.current;
    previous.current = index;
    if (!changed || !body.current) return;
    body.current.querySelector<HTMLElement>('[data-autofocus]')?.focus({ preventScroll: true });
    if (reducedMotion()) return;
    gsap.fromTo(body.current, { x: 28 * direction, opacity: 0.4 }, { x: 0, opacity: 1, duration: 0.4, ease: 'power3.out', clearProps: 'transform,opacity' });
  }, [index]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!busy) onContinue();
  };

  return (
    <form onSubmit={submit} noValidate className={cn('grid gap-8 lg:gap-12', aside ? 'lg:grid-cols-[minmax(0,1fr)_minmax(0,340px)]' : undefined, className)}>
      <div className="flex min-w-0 flex-col gap-7">
        <div className="flex flex-col gap-3">
          <p className="text-[14px] font-semibold text-violet-ink">
            Step {index + 1} of {steps.length}
          </p>
          <ol className="flex gap-1.5" aria-hidden="true">
            {steps.map((s, i) => (
              <li key={s.id} className={cn('h-1.5 flex-1 rounded-full transition-colors duration-300', i <= index ? 'bg-violet' : 'bg-haze')} />
            ))}
          </ol>
        </div>
        <div ref={body} className="flex flex-col gap-6">
          <div className="flex flex-col gap-2">
            <h2 className="font-display text-[30px] leading-[1.1] text-ink [text-wrap:balance] md:text-[40px]">{step.title}</h2>
            {step.description && <p className="max-w-[56ch] text-[16px] leading-relaxed text-ink-2 md:text-[17px]">{step.description}</p>}
          </div>
          {step.content}
          {step.error && (
            <p role="alert" className="text-[15px] font-medium text-rose-ink">
              {step.error}
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-3 pt-1">
          {index > 0 && (
            <Button variant="text" icon="chevronLeft" onClick={onBack} disabled={busy} className="mr-2">
              Back
            </Button>
          )}
          <Button type="submit" size="lg" disabled={busy} className="min-w-40">
            {busy ? busyLabel ?? 'Saving…' : last ? finishLabel : 'Continue'}
          </Button>
        </div>
      </div>
      {aside && <div className="min-w-0">{aside}</div>}
    </form>
  );
}
