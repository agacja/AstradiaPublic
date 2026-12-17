import { useEffect, useId, useLayoutEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { IconButton } from './Button';
import { cn } from './cn';
import { gsap, reducedMotion } from './motion';

/**
 * A sheet: slides up from the bottom on phones, opens as a centred dialog on
 * wider screens. Escape and the backdrop close it, focus moves inside and
 * returns to the opener, and the page behind stops scrolling.
 */
export function Sheet({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  size = 'md',
  anchorSearch = false,
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  children: ReactNode;
  /** The sheet's action row, pinned to its bottom edge. */
  footer?: ReactNode;
  size?: 'md' | 'lg';
  /** Keep a search field still while its result list changes height. */
  anchorSearch?: boolean;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const backdrop = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const descriptionId = useId();

  // The latest onClose, so an inline callback does not re-run the open effect
  // (which would move focus back to the first control on every render).
  const closeRef = useRef(onClose);
  useLayoutEffect(() => {
    closeRef.current = onClose;
  });

  useEffect(() => {
    if (!open) return;
    const opener = document.activeElement as HTMLElement | null;
    document.body.classList.add('rd-locked');
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') closeRef.current();
      if (event.key === 'Tab' && panel.current) {
        const focusable = panel.current.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), input, select, textarea, [tabindex]:not([tabindex="-1"])');
        if (!focusable.length) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    document.addEventListener('keydown', onKey);
    const focusTarget = panel.current?.querySelector<HTMLElement>('[data-autofocus]') ?? panel.current;
    focusTarget?.focus();
    if (!reducedMotion()) {
      if (backdrop.current) gsap.fromTo(backdrop.current, { opacity: 0 }, { opacity: 1, duration: 0.25, ease: 'power1.out' });
      if (panel.current) gsap.fromTo(panel.current, { y: 28 }, { y: 0, duration: 0.38, ease: 'power3.out', clearProps: 'transform' });
    }
    return () => {
      document.body.classList.remove('rd-locked');
      document.removeEventListener('keydown', onKey);
      opener?.focus?.();
    };
  }, [open]);

  if (!open) return null;
  return createPortal(
    <div className="rd-app fixed inset-0 z-[80] flex items-end justify-center md:items-center md:p-6">
      <div ref={backdrop} className="absolute inset-0 bg-[rgb(27_21_51_/_0.42)]" onClick={onClose} aria-hidden="true" />
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descriptionId : undefined}
        tabIndex={-1}
        className={cn(
          'relative flex max-h-[92vh] w-full flex-col overflow-hidden rounded-t-[28px] bg-vellum shadow-pop outline-none md:max-h-[86vh] md:rounded-[28px]',
          size === 'md' ? 'md:max-w-[560px]' : 'md:max-w-[760px]',
          anchorSearch && 'h-[92dvh] max-h-[92dvh] md:mt-[max(0px,7dvh-24px)] md:h-auto md:max-h-[86dvh] md:self-start',
        )}
      >
        <div aria-hidden="true" className="mx-auto mt-2.5 h-1.5 w-10 rounded-full bg-haze md:hidden" />
        <div className="flex items-start justify-between gap-4 px-5 pb-2 pt-4 md:px-8 md:pt-7">
          <div className="flex min-w-0 flex-col gap-1.5">
            <h2 id={titleId} className="font-display text-[28px] leading-[1.1] text-ink md:text-[32px]">{title}</h2>
            {description && <p id={descriptionId} className="text-[16px] leading-relaxed text-ink-2">{description}</p>}
          </div>
          <IconButton icon="close" label="Close" onClick={onClose} className="-mr-2 -mt-1" />
        </div>
        <div className="rd-scroll min-h-0 flex-1 overflow-y-auto px-5 pb-6 pt-2 md:px-8 md:pb-8">{children}</div>
        {footer && <div className="flex flex-wrap items-center justify-end gap-3 border-t border-line bg-vellum px-5 py-4 pb-[max(16px,env(safe-area-inset-bottom))] md:px-8">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}
