import { useEffect, useRef } from 'react';
import { reducedMotion } from '../../redesign/ui';

// A living night sky for the night cards of Your day, drawn with WebGPU in
// WGSL written for Astradia: a violet nebula of gradient noise warped twice
// through itself, with bright filaments and darker dust lanes, and stars at
// three depths, most a pixel wide, a few with a halo and the brightest with a
// faint cross of light. Colour is worked in linear light and encoded exactly,
// so the darkest sky meets the card's own colour, and a grain of one step
// keeps the dark gradients from banding. Stars are spaced in CSS pixels, so a
// small card has as few as its size calls for. The cloud slides slowly as one
// body; under the pointer it leans gently toward it and drifts a little
// faster. One GPU device serves every card,
// and a card draws only while it is on screen. Without WebGPU the card keeps
// its still stars, and with reduced motion the sky is drawn once and redrawn
// only when touched.

const WGSL = /* wgsl */ `
struct Sky {
  size: vec2f,
  pointer: vec2f,
  time: f32,
  hover: f32,
  seed: f32,
  frame: f32,
  ratio: f32,
  flashes: f32,
  pad1: f32,
  pad2: f32,
};
@group(0) @binding(0) var<uniform> sky: Sky;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
  let y = f32(i & 2u) * 2.0 - 1.0;
  return vec4f(x, y, 0.0, 1.0);
}

// Hashes without sine, so they hold steady on every GPU.
fn hash2(p: vec2f) -> vec2f {
  var q = fract(vec3f(p.x, p.y, p.x) * vec3f(0.1031, 0.1030, 0.0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.xx + q.yz) * q.zy);
}

fn hash1(p: vec2f) -> f32 {
  var q = fract(vec3f(p.x, p.y, p.x) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

// Gradient noise with a quintic fade: smooth, with no grid showing through.
fn noise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  let a = dot(hash2(i) * 2.0 - 1.0, f);
  let b = dot(hash2(i + vec2f(1.0, 0.0)) * 2.0 - 1.0, f - vec2f(1.0, 0.0));
  let c = dot(hash2(i + vec2f(0.0, 1.0)) * 2.0 - 1.0, f - vec2f(0.0, 1.0));
  let d = dot(hash2(i + vec2f(1.0, 1.0)) * 2.0 - 1.0, f - vec2f(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

const TURN = mat2x2f(0.8, 0.6, -0.6, 0.8);

// Octaves turned against each other, so no direction shows.
fn fbm(start: vec2f, octaves: i32) -> f32 {
  var p = start;
  var amp = 0.5;
  var sum = 0.0;
  for (var k = 0; k < octaves; k++) {
    sum += amp * noise(p);
    p = TURN * p * 2.03 + vec2f(1.7, 9.2);
    amp *= 0.5;
  }
  return sum;
}

// Thin bright crests: the filaments of the cloud.
fn ridges(start: vec2f) -> f32 {
  var p = start;
  var amp = 0.5;
  var sum = 0.0;
  for (var k = 0; k < 4; k++) {
    let crest = 1.0 - abs(noise(p) * 1.8);
    sum += amp * crest * crest;
    p = TURN * p * 2.11 + vec2f(3.1, 1.3);
    amp *= 0.5;
  }
  return sum;
}

const NIGHT = vec3f(0.0110, 0.0075, 0.0331);
const DEEP = vec3f(0.0194, 0.0130, 0.0595);
const PLUM = vec3f(0.0307, 0.0212, 0.1022);
const VIOLET = vec3f(0.0931, 0.0612, 0.6376);
const LAVENDER = vec3f(0.3968, 0.3325, 1.0);
const ROSE = vec3f(1.0, 0.3231, 0.4020);
const COOL = vec3f(0.7379, 0.7913, 1.0);
const WARM = vec3f(1.0, 0.8796, 0.7379);

// One depth of stars. A cell of the grid may hold a star, placed, sized and
// tinted by its hash; the neighbouring cells are read too, so no glow is cut
// at a cell's edge. Most stars are a pixel wide, a few carry a halo, and the
// brightest a faint cross of light.
fn starLayer(p: vec2f, cell: f32, density: f32, glow: f32, t: f32) -> vec3f {
  let g = p * (sky.size.y / sky.ratio) / cell;
  let home = floor(g);
  var light = vec3f(0.0);
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let id = home + vec2f(f32(i), f32(j));
      let h = hash2(id + sky.seed * 17.0);
      if (h.x > density) {
        continue;
      }
      let at = id + 0.5 + (hash2(id + 7.7) - 0.5) * 0.84;
      let off = (g - at) * cell;
      let rank = hash1(id + 3.3);
      let r2 = dot(off, off);
      let core = exp(-r2 / (0.18 + 0.4 * rank * rank)) * (0.3 + 1.2 * rank * rank);
      let bright = pow(rank, 8.0) * glow;
      let halo = exp(-sqrt(r2) / (1.0 + 3.5 * bright)) * 0.4 * bright;
      let flare = (exp(-abs(off.x) * 3.0) * exp(-abs(off.y) / 7.0) + exp(-abs(off.y) * 3.0) * exp(-abs(off.x) / 7.0)) * smoothstep(0.5, 0.95, bright);
      let twinkle = 0.84 + 0.16 * sin(t * (0.6 + 1.7 * h.y) + rank * 40.0);
      let tint = mix(COOL, WARM, pow(hash1(id + 11.1), 3.0));
      light += tint * (core + halo + flare * 0.4) * twinkle;
    }
  }
  return light;
}

// sRGB from linear light, exact, so the darkest sky meets the card's own colour.
fn encode(c: vec3f) -> vec3f {
  let low = c * 12.92;
  let high = 1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055;
  return select(high, low, c <= vec3f(0.0031308));
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
  let aspect = sky.size.x / sky.size.y;
  let uv = frag.xy / sky.size;
  let p = (uv - 0.5) * vec2f(aspect, 1.0);
  let hand = (sky.pointer - 0.5) * vec2f(aspect, 1.0);
  // The nebula's own clock, which runs faster while the pointer is on the card.
  let t = sky.time;
  let lean = hand * 0.04 * sky.hover;
  let toHand = p - hand;

  // The cloud: noise warped twice through itself. It slides slowly as one
  // body and changes shape only very slowly, as gas does, never wobbling.
  let drift = vec2f(t * 0.006, -t * 0.0035);
  let q = p * 0.95 + vec2f(sky.seed * 1.7, sky.seed * 0.9) + drift - lean;
  let w1 = vec2f(fbm(q + vec2f(0.0, t * 0.004), 4), fbm(q + vec2f(5.2, 1.3) - vec2f(t * 0.003, 0.0), 4));
  let w2 = vec2f(fbm(q + 2.2 * w1 + vec2f(1.7, 9.2), 4), fbm(q + 2.2 * w1 + vec2f(8.3, 2.8), 4));
  let body = smoothstep(-0.2, 0.55, fbm(q + 2.2 * w2, 6));
  let threads = ridges(q * 1.4 + w1);
  let lanes = smoothstep(0.05, 0.6, fbm(q * 1.8 - w2 + vec2f(11.0, 4.0), 4));

  var col = mix(NIGHT, DEEP, smoothstep(0.0, 0.5, body));
  col = mix(col, PLUM, smoothstep(0.3, 0.9, body));
  col += VIOLET * pow(body, 1.8) * 0.75;
  col += LAVENDER * pow(threads, 4.0) * pow(body, 1.5) * 0.12;
  col += ROSE * pow(body, 4.0) * 0.05;
  col *= mix(1.0, 0.55, lanes * smoothstep(0.25, 0.85, body));

  // Stars at three depths, the nearer leaning further with the pointer and
  // dimmed where the cloud is thick.
  var stars = starLayer(p - lean * 0.15, 18.0, 0.4, 0.0, t) * 0.35;
  stars += starLayer(p - lean * 0.35, 48.0, 0.35, 0.4, t * 1.2) * 0.9;
  stars += starLayer(p - lean * 0.6, 110.0, 0.3, 1.0, t * 1.4) * 1.2;
  col += stars * (1.0 - 0.55 * body * lanes);

  // A faint light where the pointer rests, and the corners kept dark.
  col += VIOLET * 0.05 * exp(-dot(toHand, toHand) * 7.0) * sky.hover;
  let v = p / vec2f(aspect, 1.0);
  col *= 1.0 - 0.28 * dot(v, v);

  // Highlights roll off softly, then a grain of a step either way so the dark
  // gradients never band.
  let shaped = encode(1.0 - exp(-col));
  let grain = (hash1(frag.xy + vec2f(sky.frame * 0.618, sky.frame * 0.382) * 61.0) - 0.5) * (2.0 / 255.0);
  return vec4f(shaped + grain, 1.0);
}

// The daily game's storm, as the landing page's and as the app's Metal one:
// the same blue sky, darker at the top, two banks of cloud drifting apart at
// two depths, a darker side behind the words, and two forks of lightning on a
// 9.2 second clock, each a quick rise and a fading afterglow. Every line is
// worked out per pixel, so it is as sharp as the screen.
const STORM_TOP = vec3f(0.0467, 0.0497, 0.2747);
const STORM_MID = vec3f(0.0723, 0.0908, 0.5520);
const STORM_LOW = vec3f(0.1529, 0.2016, 0.8069);
const MIST = vec3f(0.62, 0.70, 0.96);
const SHADE = vec3f(0.0065, 0.0097, 0.0513);
const FORK = vec3f(0.863, 0.913, 1.0);
const HALO = vec3f(0.43, 0.87, 1.0);
const FLASH = vec3f(0.624, 0.738, 1.0);

// A cloud bank's density: noise warped through itself.
fn bank(q: vec2f) -> f32 {
  let w = vec2f(fbm(q * 0.7 + vec2f(4.0, 1.3), 3), fbm(q * 0.7 + vec2f(9.1, 6.2), 3));
  return fbm(q + 0.9 * w, 5);
}

// How far a fork leans at height y (card heights from the top): sharp turns
// at three scales, as lightning has, chosen by n.
fn forkX(y: f32, n: f32) -> f32 {
  var x = 0.0;
  var amp = 0.11;
  var steps = 5.0;
  for (var k = 0; k < 3; k++) {
    let s = y * steps;
    let i = floor(s);
    let a = hash1(vec2f(i, n + f32(k) * 13.0)) - 0.5;
    let b = hash1(vec2f(i + 1.0, n + f32(k) * 13.0)) - 0.5;
    x += mix(a, b, s - i) * amp;
    amp *= 0.42;
    steps *= 3.0;
  }
  return x;
}

// A strike's brightness s seconds after it begins: up in 0.06 s, down to half
// by 0.17 s and gone by 0.48 s.
fn strike(s: f32) -> f32 {
  if (s < 0.0 || s > 0.48) {
    return 0.0;
  }
  if (s < 0.06) {
    return s / 0.06;
  }
  if (s < 0.17) {
    return mix(1.0, 0.48, (s - 0.06) / 0.11);
  }
  return mix(0.48, 0.0, (s - 0.17) / 0.31);
}

// One fork from the top at x0 down to stop: its core and glow at p, with
// height CSS pixels to the card's height.
fn fork(p: vec2f, x0: f32, stop: f32, n: f32, height: f32) -> vec3f {
  let e = 0.004;
  let x = x0 + forkX(p.y, n);
  let slope = (forkX(p.y + e, n) - forkX(p.y - e, n)) / (2.0 * e);
  let d = abs(p.x - x) * height / sqrt(1.0 + slope * slope);
  let reach = 1.0 - smoothstep(stop - 0.12, stop, p.y);
  var light = (FORK * exp(-d * d / 0.9) * 1.6 + HALO * exp(-d / 5.0) * 0.55) * reach;
  // A branch leaves a third of the way down and dies out to the side.
  let split = 0.3 + 0.1 * hash1(vec2f(n, 5.0));
  let bx = x0 + forkX(split, n) + (p.y - split) * 0.55 + forkX(p.y * 1.7, n + 31.0) * 0.6;
  let bd = abs(p.x - bx) * height * 0.86;
  let along = smoothstep(split, split + 0.02, p.y) * (1.0 - smoothstep(split + 0.08, split + 0.3, p.y));
  light += (FORK * exp(-bd * bd / 0.4) + HALO * exp(-bd / 3.5) * 0.35) * along * 0.7;
  return light;
}

@fragment
fn storm(@builtin(position) frag: vec4f) -> @location(0) vec4f {
  let uv = frag.xy / sky.size;
  let aspect = sky.size.x / sky.size.y;
  let p = vec2f(uv.x * aspect, uv.y);
  let t = sky.time;
  let seed = sky.seed;
  let height = sky.size.y / sky.ratio;

  var col = mix(STORM_TOP, STORM_MID, smoothstep(0.0, 0.48, uv.y));
  col = mix(col, STORM_LOW, smoothstep(0.48, 1.0, uv.y));

  // The far bank drifts one way, the near one the other and faster; each is
  // lighter on top than underneath.
  let far = p * 1.5 + vec2f(t * 0.010 + seed, 3.1);
  let near = p * 2.3 + vec2f(-t * 0.018 + seed * 1.3, 7.4);
  let farCloud = smoothstep(-0.05, 0.5, bank(far) + 0.15 * (1.0 - uv.y));
  let nearCloud = smoothstep(0.0, 0.55, bank(near) + 0.22 * uv.y - 0.08);
  let lit = clamp((fbm(near, 3) - fbm(near + vec2f(0.0, 0.06), 3)) * 4.0, 0.0, 1.0);
  col = mix(col, MIST * 0.34, farCloud * 0.5);
  col = mix(col, MIST * 0.58, nearCloud * 0.6);
  col += MIST * 0.16 * lit * nearCloud;

  // Two strikes on the landing page's clock, a new fork each time.
  let period = 9.2;
  let cycle = floor(t / period);
  let phase = t - cycle * period;
  for (var k = 0; k < 2; k++) {
    let start = select(5.4, 1.3, k == 0);
    let glow = strike(phase - start) * sky.flashes;
    if (glow <= 0.0) {
      continue;
    }
    let n = cycle * 2.0 + f32(k) + seed * 7.0;
    let x0 = select(0.83, 0.70, k == 0) * aspect + (hash1(vec2f(n, 2.0)) - 0.5) * 0.12;
    let stop = 0.72 + 0.2 * hash1(vec2f(n, 3.0));
    let origin = vec2f(x0, 0.0);
    let near2 = dot(p - origin, p - origin);
    col += FLASH * glow * (0.16 * exp(-near2 * 3.0) + 0.3 * (farCloud + nearCloud) * exp(-near2 * 1.6));
    col += fork(p, x0, stop, n, height) * glow;
  }

  // The side behind the words is darker, as the landing page's shade.
  let shade = select(mix(0.32, 0.0, clamp((uv.x - 0.45) / 0.43, 0.0, 1.0)), mix(0.5, 0.32, uv.x / 0.45), uv.x < 0.45);
  col = mix(col, SHADE, shade);

  let shaped = encode(clamp(col, vec3f(0.0), vec3f(1.0)));
  let grain = (hash1(frag.xy + vec2f(sky.frame * 0.618, sky.frame * 0.382) * 61.0) - 0.5) * (2.0 / 255.0);
  return vec4f(shaped + grain, 1.0);
}
`;

// ── WebGPU, typed for the little used here (TypeScript's DOM types lack it) ──
interface GpuBuffer { destroy(): void }
interface GpuPipeline { getBindGroupLayout(index: number): unknown }
interface GpuPass {
  setPipeline(pipeline: GpuPipeline): void;
  setBindGroup(index: number, group: unknown): void;
  draw(vertices: number): void;
  end(): void;
}
interface GpuDevice {
  queue: { writeBuffer(buffer: GpuBuffer, offset: number, data: Float32Array): void; submit(commands: unknown[]): void };
  createShaderModule(descriptor: { code: string }): unknown;
  createRenderPipelineAsync(descriptor: unknown): Promise<GpuPipeline>;
  createBuffer(descriptor: { size: number; usage: number }): GpuBuffer;
  createBindGroup(descriptor: unknown): unknown;
  createCommandEncoder(): { beginRenderPass(descriptor: unknown): GpuPass; finish(): unknown };
  lost: Promise<unknown>;
}
interface GpuContext {
  configure(descriptor: unknown): void;
  unconfigure(): void;
  getCurrentTexture(): { createView(): unknown };
}
interface Gpu {
  requestAdapter(): Promise<{ requestDevice(): Promise<GpuDevice> } | null>;
  getPreferredCanvasFormat(): string;
}
const UNIFORM = 0x40;
const COPY_DST = 0x08;

interface Painter { device: GpuDevice; format: string; pipeline: GpuPipeline; storm: GpuPipeline | null }

/** One device and pipeline for every card, asked for once; null without WebGPU. */
let painter: Promise<Painter | null> | null = null;
function startPainter(): Promise<Painter | null> {
  painter ??= (async () => {
    const gpu = (navigator as Navigator & { gpu?: Gpu }).gpu;
    if (!gpu) return null;
    try {
      const adapter = await gpu.requestAdapter();
      if (!adapter) return null;
      const device = await adapter.requestDevice();
      const format = gpu.getPreferredCanvasFormat();
      const module = device.createShaderModule({ code: WGSL });
      // The async form refuses a shader that does not compile, so a card keeps
      // its still stars instead of drawing nothing. The storm has its own
      // pipeline: if it fails, its card keeps its gradient and the night
      // cards are untouched.
      const make = (entryPoint: string) => device.createRenderPipelineAsync({
        layout: 'auto',
        vertex: { module, entryPoint: 'vs' },
        fragment: { module, entryPoint, targets: [{ format }] },
        primitive: { topology: 'triangle-list' },
      });
      const pipeline = await make('fs');
      const storm = await make('storm').catch(() => null);
      void device.lost.then(() => {
        painter = null;
        for (const sky of skies) sky.fade();
        skies.clear();
      });
      return { device, format, pipeline, storm };
    } catch {
      return null;
    }
  })();
  return painter;
}

interface Sky {
  visible: boolean;
  /** Redraw only on a change: reduced motion. */
  still: boolean;
  dirty: boolean;
  draw(seconds: number): void;
  fade(): void;
}
const skies = new Set<Sky>();
let frame = 0;

function wanted(sky: Sky) {
  return sky.visible && (!sky.still || sky.dirty);
}
function schedule() {
  if (frame) return;
  for (const sky of skies) {
    if (wanted(sky)) {
      frame = requestAnimationFrame(tick);
      return;
    }
  }
}
function tick(now: number) {
  frame = 0;
  for (const sky of skies) if (wanted(sky)) sky.draw(now / 1000);
  schedule();
}

/**
 * The living sky behind a night card's content. It fills its parent, follows
 * the pointer while it is over the card, and fades in over the card's still
 * stars once its first frame is drawn. The `storm` kind is the daily game's
 * blue storm instead: drawn at the screen's full sharpness (3 pixels a CSS
 * pixel at most), at 30 frames a second at most so it stays light on a phone,
 * without lightning for people who ask for reduced motion, and over the
 * card's gradient, which stays where WebGPU is missing.
 */
export function SkyShader({ seed, kind = 'night' }: { seed: number; kind?: 'night' | 'storm' }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    let gone = false;
    let stop = () => {};

    void startPainter().then((paint) => {
      const storming = kind === 'storm';
      const pipeline = storming ? paint?.storm : paint?.pipeline;
      if (gone || !paint || !pipeline) return;
      const context = canvas.getContext('webgpu') as unknown as GpuContext | null;
      if (!context) return;
      context.configure({ device: paint.device, format: paint.format, alphaMode: 'opaque' });
      const buffer = paint.device.createBuffer({ size: 48, usage: UNIFORM | COPY_DST });
      const group = paint.device.createBindGroup({
        layout: pipeline.getBindGroupLayout(0),
        entries: [{ binding: 0, resource: { buffer } }],
      });
      const uniforms = new Float32Array(12);
      const hand = { x: 0.75, y: 0.35, hover: 0, aim: 0 };
      // The nebula's clock: a second a second, a little faster while the
      // pointer is on the card, summed here so a change of pace never jumps.
      let flow = 0;
      let last = 0;
      let frames = 0;
      /** When the storm last drew, to hold it to 30 frames a second. */
      let drawn = 0;

      const sky: Sky = {
        visible: false,
        still: reducedMotion(),
        dirty: true,
        draw(seconds) {
          if (storming && !sky.still && !sky.dirty && seconds - drawn < 1 / 30 - 0.004) return;
          drawn = seconds;
          const scale = Math.min(window.devicePixelRatio || 1, storming ? 3 : 2);
          const width = Math.max(1, Math.round(canvas.clientWidth * scale));
          const height = Math.max(1, Math.round(canvas.clientHeight * scale));
          if (canvas.width !== width || canvas.height !== height) {
            canvas.width = width;
            canvas.height = height;
          }
          hand.hover = sky.still ? hand.aim : hand.hover + (hand.aim - hand.hover) * 0.08;
          flow += Math.min(last ? seconds - last : 0, 0.1) * (1 + 0.6 * hand.hover);
          last = seconds;
          frames = (frames + 1) % 1024;
          // A still storm is shown between strikes, and with no lightning.
          const time = sky.still ? (storming ? 3 : 40) : flow;
          uniforms.set([width, height, hand.x, hand.y, time, hand.hover, seed, frames, width / Math.max(canvas.clientWidth, 1), storming && !sky.still ? 1 : 0, 0, 0]);
          paint.device.queue.writeBuffer(buffer, 0, uniforms);
          const encoder = paint.device.createCommandEncoder();
          const pass = encoder.beginRenderPass({
            colorAttachments: [{
              view: context.getCurrentTexture().createView(),
              loadOp: 'clear',
              storeOp: 'store',
              clearValue: storming ? { r: 0.239, g: 0.247, b: 0.561, a: 1 } : { r: 0.106, g: 0.082, b: 0.2, a: 1 },
            }],
          });
          pass.setPipeline(pipeline);
          pass.setBindGroup(0, group);
          pass.draw(3);
          pass.end();
          paint.device.queue.submit([encoder.finish()]);
          sky.dirty = false;
          canvas.style.opacity = '1';
        },
        fade() {
          canvas.style.opacity = '0';
        },
      };

      // The card's link lies over the card, so the pointer is read from the
      // window and placed in the card's own box.
      const aim = (inside: boolean) => {
        if (!inside && hand.aim === 0) return;
        hand.aim = inside ? 1 : 0;
        sky.dirty = true;
        schedule();
      };
      const move = (event: PointerEvent) => {
        const box = canvas.getBoundingClientRect();
        const x = (event.clientX - box.left) / box.width;
        const y = (event.clientY - box.top) / box.height;
        const inside = x >= 0 && x <= 1 && y >= 0 && y <= 1;
        if (inside) {
          hand.x = x;
          hand.y = y;
        }
        aim(inside);
      };
      const leave = (event: PointerEvent) => {
        if (!event.relatedTarget) aim(false);
      };
      const sized = new ResizeObserver(() => {
        sky.dirty = true;
        schedule();
      });
      const seen = new IntersectionObserver(([entry]) => {
        sky.visible = entry.isIntersecting;
        schedule();
      });
      // The storm does not follow the pointer: only the night cards do.
      if (!storming) {
        window.addEventListener('pointermove', move, { passive: true });
        window.addEventListener('pointerout', leave);
      }
      sized.observe(canvas);
      seen.observe(canvas);
      skies.add(sky);
      schedule();

      stop = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerout', leave);
        sized.disconnect();
        seen.disconnect();
        skies.delete(sky);
        context.unconfigure();
        buffer.destroy();
      };
    });

    return () => {
      gone = true;
      stop();
    };
  }, [seed, kind]);

  return (
    <canvas
      ref={ref}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 size-full opacity-0 transition-opacity duration-700"
    />
  );
}
