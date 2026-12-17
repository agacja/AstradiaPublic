import { cn } from '../../redesign/ui';
import { avatarInitial } from '../../utils/avatar-initial';

/** Bona Nova centres its capitals in a line-height-1 box, but its J and its
 *  old-style figures sit low. Each is lifted by what it drops (measured, em). */
const INITIAL_LIFT: Record<string, number> = {
  J: 0.11, '0': 0.1, '1': 0.1, '2': 0.1, '3': 0.22, '4': 0.21, '5': 0.23, '7': 0.22, '9': 0.23, '-': 0.09, '.': 0.29, '_': 0.35, '…': 0.29,
};

const RING_OFFSET = { vellum: 'ring-offset-vellum', paper: 'ring-offset-paper', night: 'ring-offset-night' } as const;

/** A person's mark. Their picture when they have one; otherwise the first
 *  letter of their nick in the display serif, on the brand's lavender. A thin
 *  gold ring means your two charts are linked. The picture is optional
 *  everywhere: pending friend requests never carry one, and a friend may
 *  have none. */
export function Avatar({ src, email, size = 28, linked = false, surface = 'vellum', className }: {
  src?: string | null; email?: string | null; size?: number; linked?: boolean; surface?: keyof typeof RING_OFFSET; className?: string;
}) {
  const ring = linked && cn('ring-[1.5px] ring-gold-ring ring-offset-2', RING_OFFSET[surface]);
  const initial = avatarInitial(email);
  const lift = INITIAL_LIFT[initial];
  if (src) {
    return <img src={src} alt="" width={size} height={size}
      className={cn('shrink-0 rounded-full object-cover', ring, className)} style={{ width: size, height: size }} />;
  }
  return (
    <span aria-hidden="true"
      className={cn('inline-flex shrink-0 select-none items-center justify-center rounded-full bg-violet-soft font-display leading-none text-violet-deep', ring, className)}
      style={{ width: size, height: size, fontSize: Math.round(size * 0.46) }}>
      <span style={lift ? { transform: `translateY(-${lift}em)` } : undefined}>{initial}</span>
    </span>
  );
}
