// ─────────────────────────────────────────────────────────────
//  PASTE YOUR LOGO PATH HERE ↓
//
//  1. Drop your .jpg into:  astro-charts/public/
//     (e.g. astro-charts/public/logo.jpg)
//  2. Paste the path below starting with a slash:
//     const LOGO_SRC = '/logo.jpg';
//
//  (Any file in public/ is served from the site root, so
//   public/my-logo.jpg  →  '/my-logo.jpg')
// ─────────────────────────────────────────────────────────────
const LOGO_SRC = '/logo.jpg';

export function TarotLogo({ size = 64, className = '' }: { size?: number; className?: string }) {
  return (
    <img
      src={LOGO_SRC}
      alt="Astradia logo"
      height={size}
      className={className}
      style={{ height: size, width: 'auto', display: 'block', objectFit: 'contain' }}
      draggable={false}
    />
  );
}
