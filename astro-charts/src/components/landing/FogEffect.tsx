import { useEffect, useRef } from 'react';

// Canvas-2D fog (port of rauschermate/react-weather-effects Fog, MIT) + optional lightning strikes.
// Decorative overlay: absolutely fills its nearest positioned ancestor, pointer-events none.

interface FogEffectProps {
  type?: 'light' | 'dense';
  opacity?: number;
  lightning?: boolean;
  assetsBase?: string;
}

const SETTINGS = {
  light: { count: 18, fogElementRatio: 0.8, alphaMin: 0.18, alphaMax: 0.32, scaleMin: 0.7, scaleMax: 1.7, moveSpeed: 0.02 },
  dense: { count: 38, fogElementRatio: 0.35, alphaMin: 0.1, alphaMax: 0.22, scaleMin: 1.0, scaleMax: 2.2, moveSpeed: 0.04 },
};

interface Sprite {
  img: HTMLImageElement; x: number; y: number; scale: number; alpha: number;
  driftAmountX: number; driftAmountY: number; driftSpeedX: number; driftSpeedY: number;
  driftPhaseX: number; driftPhaseY: number; op: number;
}

type Bolt = { pts: [number, number][]; branch: [number, number][]; ox: number };

export function FogEffect({ type = 'light', opacity = 1, lightning = false, assetsBase = '/landing/fog/' }: FogEffectProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (reduced) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    const s = SETTINGS[type];
    let sprites: Sprite[] = [];
    const wind = { angle: 0, x: 0, y: 0 };
    let rafId = 0;
    let destroyed = false;
    let loaded = false;
    let visible = true;

    const lt: { next: number; active: { bolt: Bolt; start: number } | null } = {
      next: performance.now() + 1100 + Math.random() * 650,
      active: null,
    };

    const makeBolt = (w: number, h: number): Bolt => {
      // Keep the lightning in the banks of cloud beside the copy and the wolf.
      const phone = canvas.clientWidth <= 760;
      const left = Math.random() < 0.5;
      const min = w * (left ? (phone ? 0.01 : 0.455) : 0.865);
      const max = w * (left ? (phone ? 0.15 : 0.56) : 0.99);
      const clamp = (x: number) => Math.min(max, Math.max(min, x));
      let bx = min + Math.random() * (max - min);
      let by = h * (phone ? 0.585 : 0.13);
      const pts: [number, number][] = [[bx, by]];
      const endY = h * (phone ? 0.82 : 0.48 + Math.random() * 0.18);
      while (by < endY) {
        by += h * (0.004 + Math.random() * 0.012);
        bx = clamp(bx + (Math.random() - 0.5) * (max - min) * 0.19);
        pts.push([bx, by]);
      }
      const joint = pts[2 + Math.floor(Math.random() * (pts.length - 7))];
      const branch: [number, number][] = [joint];
      let [px, py] = joint;
      const dir = px < (min + max) / 2 ? 1 : -1;
      for (let i = 0; i < 6; i++) {
        px = clamp(px + dir * (max - min) * (Math.random() * 0.25 - 0.035));
        py += h * (0.01 + Math.random() * 0.03);
        branch.push([px, py]);
      }
      return { pts, branch, ox: pts[0][0] };
    };

    const drawLightning = (now: number) => {
      if (!lt.active && now >= lt.next) {
        lt.active = { bolt: makeBolt(canvas.width, canvas.height), start: now };
        lt.next = now + 3100 + Math.random() * 1900;
      }
      if (!lt.active) return;
      const t = now - lt.active.start;
      if (t > 520) { lt.active = null; return; }
      let flash = 0;
      for (const [at, peak] of [[0, 1], [90, 0.55], [210, 0.8]] as const) {
        if (t >= at) flash += peak * Math.exp(-(t - at) / 90);
      }
      flash = Math.min(1, flash);
      const { pts, branch, ox } = lt.active.bolt;
      const w = canvas.width, h = canvas.height;
      const grad = ctx.createRadialGradient(ox, 0, 0, ox, 0, Math.max(w, h));
      grad.addColorStop(0, `rgba(222,230,255,${(0.4 * flash).toFixed(3)})`);
      grad.addColorStop(1, `rgba(190,205,255,${(0.1 * flash).toFixed(3)})`);
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, w, h);
      if (t < 260) {
        const boltA = Math.max(0, 1 - t / 260) * (0.7 + Math.random() * 0.3);
        ctx.save();
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        ctx.shadowColor = 'rgba(178,196,255,0.95)';
        ctx.shadowBlur = 26;
        const stroke = (path: [number, number][], width: number, alpha: number) => {
          if (path.length < 2) return;
          const glow = ctx.createLinearGradient(0, path[0][1], 0, path[path.length - 1][1]);
          glow.addColorStop(0, 'rgba(238,243,255,0)');
          glow.addColorStop(0.22, `rgba(238,243,255,${alpha})`);
          glow.addColorStop(0.72, `rgba(214,231,255,${alpha})`);
          glow.addColorStop(1, 'rgba(208,227,255,0)');
          ctx.strokeStyle = glow;
          ctx.lineWidth = width;
          ctx.beginPath();
          ctx.moveTo(path[0][0], path[0][1]);
          for (let i = 1; i < path.length; i++) ctx.lineTo(path[i][0], path[i][1]);
          ctx.stroke();
        };
        stroke(pts, Math.max(1.6, w * 0.00145), boltA);
        stroke(pts, Math.max(0.9, w * 0.00069), Math.min(1, boltA * 1.4));
        stroke(branch, Math.max(0.9, w * 0.00068), boltA * 0.7);
        ctx.restore();
      }
    };

    const load = (src: string) => new Promise<HTMLImageElement>((res, rej) => {
      const i = new Image();
      i.onload = () => res(i);
      i.onerror = rej;
      i.src = src;
    });

    Promise.all([load(assetsBase + 'fog-element.png'), load(assetsBase + 'dense-fog-element.png')])
      .then(([fogImg, denseImg]) => {
        if (destroyed) return;
        sprites = Array.from({ length: s.count }).map(() => ({
          img: Math.random() < s.fogElementRatio ? fogImg : denseImg,
          x: (Math.random() - 0.5) * 2.2,
          y: (Math.random() - 0.5) * 2.2,
          scale: s.scaleMin + Math.random() * (s.scaleMax - s.scaleMin),
          alpha: s.alphaMin + Math.random() * (s.alphaMax - s.alphaMin),
          driftAmountX: 0.08 + Math.random() * 0.18,
          driftAmountY: 0.08 + Math.random() * 0.18,
          driftSpeedX: s.moveSpeed * (0.7 + Math.random() * 0.6),
          driftSpeedY: s.moveSpeed * (0.7 + Math.random() * 0.6),
          driftPhaseX: Math.random() * Math.PI * 2,
          driftPhaseY: Math.random() * Math.PI * 2,
          op: 0,
        }));
        loaded = true;
        start();
      })
      .catch(e => console.error('[FogEffect]', e));

    const resize = () => {
      canvas.width = Math.max(2, Math.floor(canvas.clientWidth * ratio));
      canvas.height = Math.max(2, Math.floor(canvas.clientHeight * ratio));
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    const frame = () => {
      if (destroyed || !visible) { rafId = 0; return; }
      rafId = requestAnimationFrame(frame);
      const t = performance.now() / 1000;
      if (Math.random() > 0.995) {
        wind.angle += (Math.random() - 0.5) * 0.2;
        if (wind.angle > Math.PI) wind.angle -= 2 * Math.PI;
        if (wind.angle < -Math.PI) wind.angle += 2 * Math.PI;
      }
      wind.x += Math.cos(wind.angle) * 0.0007;
      wind.y += Math.sin(wind.angle) * 0.0007;
      // wrap at ±1.1 with period 2.2 — prevents looping stutter, keep exactly
      if (wind.x > 1.1) wind.x -= 2.2;
      if (wind.x < -1.1) wind.x += 2.2;
      if (wind.y > 1.1) wind.y -= 2.2;
      if (wind.y < -1.1) wind.y += 2.2;

      const w = canvas.width, h = canvas.height;
      ctx.clearRect(0, 0, w, h);
      for (const sp of sprites) {
        let x = sp.x + wind.x + Math.sin(t * sp.driftSpeedX + sp.driftPhaseX) * sp.driftAmountX;
        let y = sp.y + wind.y + Math.cos(t * sp.driftSpeedY + sp.driftPhaseY) * sp.driftAmountY;
        if (x > 1.1) x -= 2.2;
        if (x < -1.1) x += 2.2;
        if (y > 1.1) y -= 2.2;
        if (y < -1.1) y += 2.2;
        const visible = x > -1 && x < 1 && y > -1 && y < 1;
        const target = visible ? sp.alpha : 0;
        sp.op += (target - sp.op) * 0.05;
        if (sp.op < 0.004) continue;
        const size = (sp.scale / 1.534) * h; // fov-75 camera at z=1 sees ~1.534 world units
        const px = (x * 0.5 + 0.5) * w;
        const py = (1 - (y * 0.5 + 0.5)) * h;
        ctx.globalAlpha = Math.min(1, sp.op * opacity);
        ctx.drawImage(sp.img, px - size / 2, py - size / 2, size, size);
      }
      ctx.globalAlpha = 1;
      if (lightning) drawLightning(performance.now());
    };

    // Stop painting the full-size canvas once the visitor scrolls past the sky.
    const start = () => { if (!destroyed && loaded && visible && !rafId) rafId = requestAnimationFrame(frame); };
    const stop = () => { cancelAnimationFrame(rafId); rafId = 0; };
    const io = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      if (visible) start(); else stop();
    }, { rootMargin: '25%' });
    io.observe(canvas);

    return () => {
      destroyed = true;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      io.disconnect();
    };
  }, [type, opacity, lightning, assetsBase]);

  return (
    <canvas
      ref={canvasRef}
      style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', display: 'block', pointerEvents: 'none', zIndex: 0 }}
      aria-hidden="true"
    />
  );
}
