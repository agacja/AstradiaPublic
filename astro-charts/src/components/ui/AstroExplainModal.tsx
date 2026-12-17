import type { ReactNode } from 'react';
import type { DetailSection } from '../../utils/astro-explain';
import { Meter, Sheet, tidy } from '../../redesign/ui';

export interface AstroExplainModalProps {
  title: string;
  /** Line under the title (e.g. "Trine · orb 1.2°"). */
  subtitle?: string;
  /** Optional strength meter (from `orbStrength`). */
  strength?: { label: string; pct: number } | null;
  /** The takeaway, shown first (e.g. a reading headline). */
  lead?: string;
  /** Titled sections; the content comes from `src/utils/astro-explain.ts`. */
  sections?: DetailSection[];
  /** Extra custom content rendered after the sections. */
  children?: ReactNode;
  wide?: boolean;
  onClose: () => void;
}

const sentenceCase = (text: string) => (text === text.toUpperCase() ? text.charAt(0) + text.slice(1).toLowerCase() : text);

/**
 * The tap-to-explain reading for any planet, aspect or transit. A sheet on
 * phones, a dialog on wider screens; the takeaway leads, the sections follow.
 */
export function AstroExplainModal({ title, subtitle, strength, lead, sections = [], children, wide, onClose }: AstroExplainModalProps) {
  return (
    <Sheet open onClose={onClose} title={tidy(title)} description={subtitle ? tidy(subtitle) : undefined} size={wide ? 'lg' : 'md'}>
      <div className="flex flex-col gap-6">
        {strength && (
          <div className="flex flex-col gap-2">
            <div className="flex items-baseline justify-between gap-4 text-[15px]">
              <span className="font-semibold text-ink">Strength</span>
              <span className="text-ink-2">{strength.label}</span>
            </div>
            <Meter value={strength.pct} tone="violet" label="Strength" />
          </div>
        )}
        {lead && <p className="text-[19px] leading-snug text-ink [text-wrap:pretty]">{tidy(lead)}</p>}
        {sections.map((section, i) => (
          <div key={i} className="flex flex-col gap-1.5">
            <h3 className="text-[15px] font-semibold text-violet-ink">{tidy(sentenceCase(section.head))}</h3>
            <p className="text-[16px] leading-relaxed text-ink-2">{tidy(section.body)}</p>
          </div>
        ))}
        {children}
      </div>
    </Sheet>
  );
}
