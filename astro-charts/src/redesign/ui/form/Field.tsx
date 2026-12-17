import { forwardRef, useId, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from 'react';
import { cn } from '../cn';

/** A label, the control, then either the error (when there is one) or the hint. */
export function Field({
  label,
  hint,
  error,
  children,
  className,
  htmlFor,
}: {
  label: ReactNode;
  hint?: ReactNode;
  error?: string;
  children: ReactNode;
  className?: string;
  htmlFor?: string;
}) {
  return (
    <div className={cn('flex min-w-0 flex-col gap-2', className)}>
      <label htmlFor={htmlFor} className="text-[15px] font-semibold text-ink">
        {label}
      </label>
      {children}
      {error ? (
        <p role="alert" className="text-[14px] font-medium leading-snug text-rose-ink">
          {error}
        </p>
      ) : (
        hint && <p className="text-[14px] leading-snug text-ink-muted">{hint}</p>
      )}
    </div>
  );
}

export const inputClass =
  'h-12 w-full min-w-0 rounded-[12px] border border-line-strong bg-vellum px-4 text-[16px] text-ink placeholder:text-[#8f88b3] transition-colors duration-200 hover:border-[#c4b9ec] focus:border-violet focus:outline-none focus-visible:outline-none focus:ring-4 focus:ring-[rgb(86_70_209_/_0.14)] aria-[invalid=true]:border-rose';

export const TextInput = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(function TextInput({ className, ...rest }, ref) {
  return <input ref={ref} className={cn(inputClass, className)} {...rest} />;
});

export const TextArea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(function TextArea({ className, ...rest }, ref) {
  return <textarea ref={ref} className={cn(inputClass, 'h-auto min-h-28 resize-y py-3 leading-relaxed', className)} {...rest} />;
});

/** An on/off switch. The track fills violet; the knob slides. */
export function Switch({
  checked,
  onChange,
  label,
  description,
  className,
  disabled,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: ReactNode;
  description?: ReactNode;
  className?: string;
  disabled?: boolean;
}) {
  const id = useId();
  return (
    <div className={cn('flex items-start justify-between gap-4', className)}>
      <div className="flex min-w-0 flex-col gap-0.5">
        <label htmlFor={id} className="cursor-pointer text-[16px] font-semibold text-ink">
          {label}
        </label>
        {description && <p className="text-[14px] leading-snug text-ink-muted">{description}</p>}
      </div>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          'relative mt-0.5 inline-flex h-[28px] w-[48px] shrink-0 items-center rounded-full transition-colors duration-200 disabled:opacity-50',
          checked ? 'bg-violet' : 'bg-line-strong',
        )}
      >
        <span
          aria-hidden="true"
          className={cn(
            'inline-block size-[22px] rounded-full bg-vellum shadow-[0_1px_2px_rgb(31_26_61_/_0.25)] transition-transform duration-200',
            checked ? 'translate-x-[23px]' : 'translate-x-[3px]',
          )}
        />
      </button>
    </div>
  );
}

/** Large tappable choices for a single answer ("Where I was born" / "Somewhere else"). */
export function ChoiceCards<T extends string>({
  value,
  onChange,
  options,
  label,
  columns = 2,
}: {
  value: T;
  onChange: (value: T) => void;
  options: { value: T; title: ReactNode; description?: ReactNode }[];
  label: string;
  columns?: 1 | 2 | 3;
}) {
  const name = useId();
  return (
    <div role="radiogroup" aria-label={label} className={cn('grid gap-3', columns === 1 ? 'grid-cols-1' : columns === 2 ? 'grid-cols-1 sm:grid-cols-2' : 'grid-cols-1 sm:grid-cols-3')}>
      {options.map((option) => {
        const on = option.value === value;
        return (
          <label
            key={option.value}
            className={cn(
              'flex cursor-pointer items-start gap-3 rounded-[16px] border p-4 transition-colors duration-200',
              on ? 'border-violet bg-violet-wash' : 'border-line-strong bg-vellum hover:border-[#c4b9ec]',
            )}
          >
            <input type="radio" name={name} checked={on} onChange={() => onChange(option.value)} className="peer sr-only" />
            <span
              aria-hidden="true"
              className={cn('mt-0.5 inline-flex size-5 shrink-0 items-center justify-center rounded-full border-2 peer-focus-visible:ring-4 peer-focus-visible:ring-[rgb(86_70_209_/_0.25)]', on ? 'border-violet' : 'border-[#b7aee0]')}
            >
              {on && <span className="size-2.5 rounded-full bg-violet" />}
            </span>
            <span className="flex min-w-0 flex-col gap-0.5">
              <span className="text-[16px] font-semibold text-ink">{option.title}</span>
              {option.description && <span className="text-[14px] leading-snug text-ink-muted">{option.description}</span>}
            </span>
          </label>
        );
      })}
    </div>
  );
}
