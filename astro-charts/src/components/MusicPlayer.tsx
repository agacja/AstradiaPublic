// Cosmic Frequency Music Player
// Generates pure frequency tones associated with abundance and prosperity
import { useState, useEffect, useRef, useCallback } from 'react';
import { Music, Play, Pause, Volume2, VolumeX, ChevronUp, ChevronDown } from 'lucide-react';
import { SoundControl } from '../redesign/shell/SoundControl';

interface FrequencyTrack {
  name: string;
  frequency: number;
  description: string;
  color: string;
  /** Composed piece instead of a pure drone: 'funk' | 'ballad'. */
  composed?: 'funk' | 'ballad';
}

const FREQUENCY_TRACKS: FrequencyTrack[] = [
  {
    name: '432 Hz',
    frequency: 432,
    description: 'Universal Harmony',
    color: '#818cf8' // Indigo
  },
  {
    name: '639 Hz Groove',
    frequency: 639,
    description: 'Heart Chakra · Smooth Groove',
    color: '#f43f5e', // Rose
    composed: 'funk',
  },
  {
    name: '639 Hz Ballad',
    frequency: 639,
    description: 'Heart Chakra · Healing',
    color: '#fb7185', // Soft rose
    composed: 'ballad',
  },
  {
    name: '528 Hz',
    frequency: 528,
    description: 'Miracle Tone',
    color: '#22c55e' // Green
  },
  {
    name: '639 Hz',
    frequency: 639,
    description: 'Heart Connection',
    color: '#ec4899' // Pink
  },
  {
    name: '888 Hz',
    frequency: 888,
    description: 'Infinite Abundance',
    color: '#fbbf24' // Gold
  },
  {
    name: '183.58 Hz',
    frequency: 183.58,
    description: 'Jupiter Frequency',
    color: '#f97316' // Orange
  },
  {
    name: '963 Hz',
    frequency: 963,
    description: 'Divine Connection',
    color: '#a855f7' // Purple
  },
];

/**
 * `floating` (default) is the original widget, still used by the landing page.
 * `shell` is the redesigned app's top-bar control; same audio engine.
 */
export function MusicPlayer({ variant = 'floating' }: { variant?: 'floating' | 'shell' } = {}) {
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentTrack, setCurrentTrack] = useState(0);
  const [volume, setVolume] = useState(0.3);
  const [isMuted, setIsMuted] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);

  const audioContextRef = useRef<AudioContext | null>(null);
  const oscillatorRef = useRef<OscillatorNode | null>(null);
  const gainNodeRef = useRef<GainNode | null>(null);
  const grooveTimerRef = useRef<number | null>(null);
  const grooveNodesRef = useRef<AudioNode[]>([]);

  // ── 639 Hz HEART-CHAKRA GROOVE ─────────────────────────────────────────────
  // EVERYTHING is 639-aligned: the tonal root of the piece IS the heart tone.
  // E = 639 Hz is the tonic; every note is a just-intonation ratio of 639
  // (octaves 639/2ⁿ, minor third 6/5, fourth 4/3, fifth 3/2, seventh 16/9),
  // so the whole composition — pad, sub, every bass note — is a harmonic of
  // the heart-chakra frequency, not music with a 639 layer on top. The riff is
  // an ORIGINAL line in the driving minor-funk style of Smooth Criminal (the
  // actual MJ melody is copyrighted; a key + rhythmic feel are not).
  const createGroove = useCallback(() => {
    if (!audioContextRef.current) {
      audioContextRef.current = new (window.AudioContext || (window as any).webkitAudioContext)();
    }
    const ctx = audioContextRef.current;
    const master = ctx.createGain();
    master.gain.setValueAtTime((isMuted ? 0 : volume) * 0.5, ctx.currentTime);
    master.connect(ctx.destination);
    gainNodeRef.current = master; // volume slider drives the whole groove

    // Heart drone: 639 Hz + sub-octave, breathing slowly via LFO
    const pad = ctx.createOscillator();
    pad.type = 'sine';
    pad.frequency.value = 639;
    const padGain = ctx.createGain();
    padGain.gain.value = 0.16;
    const sub = ctx.createOscillator();
    sub.type = 'sine';
    sub.frequency.value = 639 / 2; // 319.5
    const subGain = ctx.createGain();
    subGain.gain.value = 0.10;
    const lfo = ctx.createOscillator();
    lfo.frequency.value = 0.15; // slow breath
    const lfoGain = ctx.createGain();
    lfoGain.gain.value = 0.05;
    lfo.connect(lfoGain); lfoGain.connect(padGain.gain);
    pad.connect(padGain); padGain.connect(master);
    sub.connect(subGain); subGain.connect(master);
    pad.start(); sub.start(); lfo.start();
    grooveNodesRef.current = [pad, sub, lfo, padGain, subGain, lfoGain, master];

    // Bass riff — E minor with E = 639/4 = 159.75 Hz as the root: every note
    // is 639 × 2ⁿ × a just ratio, i.e. a pure harmonic of the heart tone.
    const E = 639 / 4; // 159.75 Hz — the tonic; all chord roots derive from it
    // ── FULL ARRANGEMENT, Smooth-Criminal energy (style, not the melody) ──
    // What makes SC feel like SC and is legally style, not composition:
    // relentless machine-gun 16th-note bass pump on the tonic with octave
    // pops, a minor i–VII–VI harmonic loop (Em–D–C), tight kick/snare
    // backbeat, driving 16th hats, and offbeat minor-chord synth stabs.
    // 4-bar loop, 64 sixteenth-steps @ 118 BPM. All roots are ratios of 639.
    const CHORD_ROOTS: Record<string, number> = { Em: E, D: E * 8 / 9, C: E * 4 / 5 };
    // per-bar harmony: | Em | Em | C | D |
    const BAR_CHORD = ['Em', 'Em', 'C', 'D'] as const;
    // Bass: syncopated gallop — 16ths broken by sharp rests on the "e"s, the
    // SC-era rhythmic signature (feel, not the song's pitch contour).
    // 'R' root · 'O' octave-up pop · 'F' fifth · 'S' subtonic passing note
    const BASS_BAR = ['R', null, 'R', 'R', 'R', null, 'O', 'R', 'R', null, 'R', 'R', 'F', 'S', 'R', null] as const;
    const KICK  = [0, 6, 8, 14];       // driving rock-funk kick
    const SNARE = [4, 12];             // backbeat on 2 & 4
    const STAB  = [2, 7, 10];          // offbeat chord stabs
    const BPM = 118;
    const stepDur = 60 / BPM / 4; // 16th note
    let step = 0;
    let nextTime = ctx.currentTime + 0.1;

    const bassNote = (freq: number, t: number, accent: number) => {
      const osc = ctx.createOscillator();
      osc.type = 'sawtooth';
      osc.frequency.value = freq;
      const lp = ctx.createBiquadFilter();
      lp.type = 'lowpass';
      lp.frequency.value = 560;
      lp.Q.value = 7;
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.5 * accent, t + 0.010); // machine-gun attack
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.16);        // staccato
      osc.connect(lp); lp.connect(g); g.connect(master);
      osc.start(t); osc.stop(t + 0.18);
    };
    const stab = (root: number, t: number) => {
      // short minor-triad hit (root, 6/5, 3/2) an octave up — 80s funk stab
      for (const ratio of [2, 2 * 6 / 5, 2 * 3 / 2]) {
        const osc = ctx.createOscillator();
        osc.type = 'square';
        osc.frequency.value = root * ratio;
        const g = ctx.createGain();
        g.gain.setValueAtTime(0.0001, t);
        g.gain.exponentialRampToValueAtTime(0.06, t + 0.008);
        g.gain.exponentialRampToValueAtTime(0.0001, t + 0.09);
        osc.connect(g); g.connect(master);
        osc.start(t); osc.stop(t + 0.1);
      }
    };
    const kick = (t: number) => {
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(150, t);
      osc.frequency.exponentialRampToValueAtTime(45, t + 0.09);
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.5, t);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.13);
      osc.connect(g); g.connect(master);
      osc.start(t); osc.stop(t + 0.15);
    };
    const noise = (t: number, len: number, hpFreq: number, vol: number) => {
      const buf = ctx.createBuffer(1, Math.max(1, ctx.sampleRate * len), ctx.sampleRate);
      const d = buf.getChannelData(0);
      for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length);
      const src = ctx.createBufferSource();
      src.buffer = buf;
      const hp = ctx.createBiquadFilter();
      hp.type = 'highpass';
      hp.frequency.value = hpFreq;
      const g = ctx.createGain();
      g.gain.value = vol;
      src.connect(hp); hp.connect(g); g.connect(master);
      src.start(t);
    };
    const snare = (t: number) => {
      noise(t, 0.12, 1800, 0.16);
      const body = ctx.createOscillator();
      body.type = 'triangle';
      body.frequency.value = 639 / 3.2; // ~200 Hz body, still 639-derived
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.12, t);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.08);
      body.connect(g); g.connect(master);
      body.start(t); body.stop(t + 0.1);
    };

    // lookahead scheduler — smooth timing regardless of UI jank
    grooveTimerRef.current = window.setInterval(() => {
      while (nextTime < ctx.currentTime + 0.18) {
        const bar = Math.floor(step / 16) % 4;
        const pos = step % 16;
        const root = CHORD_ROOTS[BAR_CHORD[bar]];
        // bass
        const kind = BASS_BAR[pos];
        const accent = pos % 4 === 0 ? 1.0 : 0.72; // downbeat accents
        if (kind === 'R') bassNote(root, nextTime, accent);
        else if (kind === 'O') bassNote(root * 2, nextTime, 0.85);     // octave pop
        else if (kind === 'F') bassNote(root * 3 / 2, nextTime, 0.8);  // fifth
        else if (kind === 'S') bassNote(root * 8 / 9, nextTime, 0.75); // passing subtonic
        // drums
        if (KICK.includes(pos)) kick(nextTime);
        if (SNARE.includes(pos)) snare(nextTime);
        noise(nextTime, 0.03, 7500, pos % 2 === 0 ? 0.055 : 0.035); // 16th hats
        // stabs (skip bar 1 so the groove breathes before harmony enters)
        if (bar !== 0 && STAB.includes(pos)) stab(root, nextTime);
        nextTime += stepDur;
        step++;
      }
    }, 40);
  }, [volume, isMuted]);

  const stopGroove = useCallback(() => {
    if (grooveTimerRef.current !== null) {
      window.clearInterval(grooveTimerRef.current);
      grooveTimerRef.current = null;
    }
    for (const n of grooveNodesRef.current) {
      try { (n as OscillatorNode).stop?.(); } catch { /* not an oscillator */ }
      try { n.disconnect(); } catch { /* already gone */ }
    }
    grooveNodesRef.current = [];
  }, []);

  // ── 639 Hz HEALING BALLAD ──────────────────────────────────────────────────
  // No steady drone this time — the MUSIC carries the frequency. E = 639 Hz is
  // the tonic (E5 = 639 exactly; the bass root is 639/4), and every note is a
  // just-intonation ratio of it. An ORIGINAL piece in the gentle-ballad style
  // of Heal the World — slow ~76 BPM, warm major key, soft chord swells,
  // lullaby arpeggios, a sparse original melody, and a heartbeat pulse at
  // 639/8 Hz. The actual MJ melody is copyrighted and is not quoted — there is
  // no "few seconds are free" rule; a recognizable hook infringes at any length.
  const createBallad = useCallback(() => {
    if (!audioContextRef.current) {
      audioContextRef.current = new (window.AudioContext || (window as any).webkitAudioContext)();
    }
    const ctx = audioContextRef.current;
    const master = ctx.createGain();
    master.gain.setValueAtTime((isMuted ? 0 : volume) * 0.5, ctx.currentTime);
    master.connect(ctx.destination);
    gainNodeRef.current = master;
    grooveNodesRef.current = [master];

    const E3 = 639 / 4; // 159.75 — tonic bass register; E5 = 639 exactly
    const BPM = 76;
    const beat = 60 / BPM;
    const eighth = beat / 2;

    // ── A ~3:16 THROUGH-COMPOSED ARRANGEMENT (62 bars, 9 sections) ──
    // Ballad FORM mirrors the Heal-the-World arc (form is not copyrightable):
    // intro → verse → chorus → verse → chorus → bridge → chorus → chorus
    // MODULATED UP A WHOLE STEP (the classic climactic lift) → outro.
    // Five distinct original themes so nothing loops mechanically.
    // Chord roots as ratios of E: I=1 · ii=9/8m · IV=2/3 · V=3/4 · vi=5/6m
    type Bar = { r: number; m?: boolean };
    const I = { r: 1 }, ii = { r: 9 / 8, m: true }, IV = { r: 2 / 3 }, V = { r: 3 / 4 }, vi = { r: 5 / 6, m: true };
    type Note = [number, number, number]; // [beat-in-theme, ratio of 639, length in beats]
    // Verse themes — gentle, stepwise, low register
    const A1: Note[] = [[0, 3/4, 1.5], [1.5, 5/6, 0.5], [2, 1, 1.5], [3.5, 5/6, 0.5], [4, 3/4, 2], [6, 2/3, 2], [8, 3/4, 1], [9, 5/6, 1], [10, 1, 1.5], [11.5, 9/8, 0.5], [12, 1, 3]];
    const A2: Note[] = [[0, 1, 1.5], [1.5, 9/8, 0.5], [2, 5/4, 1.5], [3.5, 9/8, 0.5], [4, 1, 2], [6, 5/6, 2], [8, 2/3, 1], [9, 3/4, 1], [10, 5/6, 2], [12, 3/4, 3.5]];
    // Chorus themes — soaring, higher, longer notes
    const B1: Note[] = [[0, 5/4, 2], [2, 4/3, 1], [3, 3/2, 1], [4, 5/4, 2], [6, 1, 2], [8, 4/3, 2], [10, 5/4, 1], [11, 9/8, 1], [12, 5/4, 3]];
    const B2: Note[] = [[0, 3/2, 2], [2, 5/3, 1], [3, 3/2, 1], [4, 5/4, 2], [6, 4/3, 2], [8, 5/4, 1.5], [9.5, 9/8, 0.5], [10, 1, 2], [12, 9/8, 1], [13, 1, 2.5]];
    // Bridge theme — THE contour: down · down · up · down · down · UUUUP.
    // Two falling phrases, then a four-step ascent into a held high B5 climax.
    const C1: Note[] = [
      [0, 1, 1], [1, 5/6, 1], [2, 3/4, 1.5], [3.5, 5/6, 0.5],   // down, down, (up)
      [4, 3/4, 1], [5, 2/3, 3],                                  // down, down — the floor
      [8, 3/4, 1], [9, 1, 1], [10, 5/4, 1], [11, 4/3, 1],        // the climb…
      [12, 3/2, 4],                                              // …UUUUP: held B5 climax
    ];
    const HOLD: Note[] = [[0, 1, 6]]; // outro: one long resolving tonic

    interface Section { prog: Bar[]; themes: Note[][]; arp: boolean; heart: boolean; strings: boolean; melBoost: number; level: number; shift: number }
    const SECTIONS: Section[] = [
      { prog: [I, IV], themes: [], arp: true, heart: false, strings: false, melBoost: 1, level: 0.65, shift: 1 },                             // intro — solo piano
      { prog: [I, vi, IV, V, I, vi, ii, V], themes: [A1, A2], arp: true, heart: false, strings: false, melBoost: 1, level: 0.85, shift: 1 },  // verse 1 — piano
      { prog: [IV, V, I, vi, IV, V, I, I], themes: [B1, B2], arp: true, heart: true, strings: true, melBoost: 1, level: 1.0, shift: 1 },      // chorus 1 — violins beam in
      { prog: [I, vi, IV, V, I, vi, ii, V], themes: [A2, A1], arp: true, heart: false, strings: false, melBoost: 1, level: 0.9, shift: 1 },   // verse 2
      { prog: [IV, V, I, vi, IV, V, I, I], themes: [B1, B2], arp: true, heart: true, strings: true, melBoost: 1, level: 1.0, shift: 1 },      // chorus 2
      { prog: [vi, IV, I, V, vi, IV, ii, V], themes: [C1, C1], arp: false, heart: false, strings: true, melBoost: 1.5, level: 0.85, shift: 1 }, // BRIDGE — prominent
      { prog: [IV, V, I, vi, IV, V, I, I], themes: [B1, B2], arp: true, heart: true, strings: true, melBoost: 1.1, level: 1.05, shift: 1 },   // final chorus
      { prog: [IV, V, I, vi, IV, V, I, I], themes: [B2, B1], arp: true, heart: true, strings: true, melBoost: 1.15, level: 1.1, shift: 9/8 }, // MODULATED — full lift
      { prog: [I, IV, I, I], themes: [HOLD], arp: true, heart: false, strings: true, melBoost: 1, level: 0.55, shift: 9/8 },                   // outro, stays lifted
    ];

    // Flatten into a per-bar timeline: chord + texture + melody notes in-bar
    interface FlatBar { chord: Bar; arp: boolean; heart: boolean; strings: boolean; melBoost: number; level: number; shift: number; notes: Note[] }
    const bars: FlatBar[] = [];
    for (const sec of SECTIONS) {
      const secStart = bars.length;
      for (let b = 0; b < sec.prog.length; b++) {
        bars.push({ chord: sec.prog[b], arp: sec.arp, heart: sec.heart, strings: sec.strings, melBoost: sec.melBoost, level: sec.level, shift: sec.shift, notes: [] });
      }
      sec.themes.forEach((theme, g) => {
        for (const [at, ratio, len] of theme) {
          const barIdx = secStart + g * 4 + Math.floor(at / 4);
          if (bars[barIdx]) bars[barIdx].notes.push([at % 4, ratio, len]);
        }
      });
    }

    let barIndex = 0;
    let inBar = 0; // eighth within bar (0..7)
    let nextTime = ctx.currentTime + 0.15;

    // ── VOICES ──
    // PIANO: percussive strike — fast attack, natural exponential decay, three
    // partials. No sustain = no reedy "harmonica" character.
    const piano = (freq: number, t: number, dur: number, vol: number) => {
      const partials: Array<[number, number, OscillatorType]> = [[1, 1, 'triangle'], [2, 0.3, 'sine'], [3, 0.1, 'sine']];
      for (const [mult, gv, type] of partials) {
        const osc = ctx.createOscillator();
        osc.type = type;
        osc.frequency.value = freq * mult;
        const g = ctx.createGain();
        const v = Math.max(0.001, vol * gv);
        g.gain.setValueAtTime(0.0001, t);
        g.gain.exponentialRampToValueAtTime(v, t + 0.008);          // hammer strike
        g.gain.exponentialRampToValueAtTime(v * 0.22, t + 0.4);     // string decay
        g.gain.exponentialRampToValueAtTime(0.0001, t + Math.max(0.7, dur));
        osc.connect(g); g.connect(master);
        osc.start(t); osc.stop(t + Math.max(0.7, dur) + 0.05);
      }
    };
    // VIOLIN ENSEMBLE: three detuned bowed saws through a lowpass, slow bow
    // attack, gentle vibrato — the uplifting "beam" on choruses.
    const strings = (freq: number, t: number, dur: number, vol: number) => {
      const lp = ctx.createBiquadFilter();
      lp.type = 'lowpass'; lp.frequency.value = 2600; lp.Q.value = 0.4;
      const g = ctx.createGain();
      const v = Math.max(0.001, vol);
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(v, t + 0.35);             // bow swell
      g.gain.setValueAtTime(v, t + Math.max(0.35, dur - 0.5));
      g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
      lp.connect(g); g.connect(master);
      const vib = ctx.createOscillator();
      vib.frequency.value = 5.5;
      const vibG = ctx.createGain();
      vibG.gain.value = freq * 0.004;                               // subtle vibrato
      vib.connect(vibG);
      for (const det of [0.996, 1, 1.005]) {
        const o = ctx.createOscillator();
        o.type = 'sawtooth';
        o.frequency.value = freq * det;
        vibG.connect(o.frequency);
        o.connect(lp);
        o.start(t); o.stop(t + dur + 0.05);
      }
      vib.start(t); vib.stop(t + dur + 0.05);
    };
    const bassNote = (freq: number, t: number, dur: number, vol: number) => {
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.value = freq;
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(Math.max(0.001, vol), t + 0.15);
      g.gain.setValueAtTime(Math.max(0.001, vol), t + dur - 0.4);
      g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
      osc.connect(g); g.connect(master);
      osc.start(t); osc.stop(t + dur + 0.05);
    };

    grooveTimerRef.current = window.setInterval(() => {
      while (nextTime < ctx.currentTime + 0.25) {
        const bar = bars[barIndex];
        const third = bar.chord.m ? 6 / 5 : 5 / 4;
        const lv = bar.level;
        const chordRoot4 = E3 * bar.chord.r * 2 * bar.shift; // E4-ish register

        if (inBar === 0) {
          const barDur = beat * 4;
          // PIANO comping: chord strike on beats 1 & 3 (no organ swells)
          for (const beatAt of [0, 2]) {
            const t = nextTime + beatAt * beat;
            piano(chordRoot4, t, beat * 1.8, 0.05 * lv);
            piano(chordRoot4 * third, t, beat * 1.8, 0.04 * lv);
            piano(chordRoot4 * 3 / 2, t, beat * 1.8, 0.04 * lv);
          }
          bassNote(E3 * bar.chord.r * bar.shift, nextTime, barDur, 0.065 * lv);
          // VIOLIN ensemble pad on chorus/bridge bars — the uplifting beam
          if (bar.strings) {
            strings(chordRoot4, nextTime, barDur, 0.028 * lv);
            strings(chordRoot4 * third, nextTime, barDur, 0.022 * lv);
            strings(chordRoot4 * 3 / 2, nextTime, barDur, 0.022 * lv);
          }
          // MELODY on piano; violins double the held notes an octave up
          for (const [at, ratio, len] of bar.notes) {
            const t = nextTime + at * beat;
            piano(639 * ratio * bar.shift, t, beat * len, 0.1 * lv * bar.melBoost);
            if (bar.strings && len >= 2) {
              strings(639 * ratio * bar.shift * 2, t, beat * len, 0.03 * lv * bar.melBoost);
            }
          }
        }
        if (bar.arp) {
          const arpRatios = [1, 3 / 2, third * 2, 3 / 2, 2, 3 / 2, third * 2, 3 / 2];
          piano(chordRoot4 * arpRatios[inBar], nextTime, eighth * 1.8, 0.03 * lv);
        }
        // heartbeat on beats 1 & 3 — the pulse itself tuned to 639/8 Hz
        if (bar.heart && (inBar === 0 || inBar === 4)) {
          bassNote((639 / 8) * bar.shift, nextTime, 0.25, 0.14 * lv);
        }

        nextTime += eighth;
        inBar++;
        if (inBar === 8) {
          inBar = 0;
          barIndex++;
          if (barIndex >= bars.length) barIndex = 2; // loop back into verse 1
        }
      }
    }, 50);
  }, [volume, isMuted]);

  // Create smooth binaural-like sound with harmonics
  const createTone = useCallback((frequency: number) => {
    if (!audioContextRef.current) {
      audioContextRef.current = new (window.AudioContext || (window as any).webkitAudioContext)();
    }

    const ctx = audioContextRef.current;

    // Stop existing oscillator
    if (oscillatorRef.current) {
      oscillatorRef.current.stop();
      oscillatorRef.current.disconnect();
    }

    // Create main oscillator
    const oscillator = ctx.createOscillator();
    const gainNode = ctx.createGain();

    // Create a subtle second oscillator for richness (slightly detuned)
    const oscillator2 = ctx.createOscillator();
    const gainNode2 = ctx.createGain();

    // Create a sub-harmonic for depth
    const oscillator3 = ctx.createOscillator();
    const gainNode3 = ctx.createGain();

    // Main tone
    oscillator.type = 'sine';
    oscillator.frequency.setValueAtTime(frequency, ctx.currentTime);

    // Slightly detuned for shimmer
    oscillator2.type = 'sine';
    oscillator2.frequency.setValueAtTime(frequency * 1.002, ctx.currentTime);

    // Sub-harmonic
    oscillator3.type = 'sine';
    oscillator3.frequency.setValueAtTime(frequency / 2, ctx.currentTime);

    // Volume levels
    const effectiveVolume = isMuted ? 0 : volume;
    gainNode.gain.setValueAtTime(effectiveVolume * 0.5, ctx.currentTime);
    gainNode2.gain.setValueAtTime(effectiveVolume * 0.3, ctx.currentTime);
    gainNode3.gain.setValueAtTime(effectiveVolume * 0.2, ctx.currentTime);

    // Connect nodes
    oscillator.connect(gainNode);
    oscillator2.connect(gainNode2);
    oscillator3.connect(gainNode3);

    gainNode.connect(ctx.destination);
    gainNode2.connect(ctx.destination);
    gainNode3.connect(ctx.destination);

    // Start oscillators
    oscillator.start();
    oscillator2.start();
    oscillator3.start();

    oscillatorRef.current = oscillator;
    gainNodeRef.current = gainNode;

    // Store additional oscillators for cleanup
    (oscillatorRef.current as any)._extras = [oscillator2, oscillator3];
  }, [volume, isMuted]);

  const stopTone = useCallback(() => {
    if (oscillatorRef.current) {
      try {
        oscillatorRef.current.stop();
        // Stop extra oscillators
        const extras = (oscillatorRef.current as any)._extras;
        if (extras) {
          extras.forEach((osc: OscillatorNode) => {
            try { osc.stop(); } catch {}
          });
        }
      } catch {}
      oscillatorRef.current = null;
    }
  }, []);

  // Handle play/pause
  const togglePlay = useCallback(() => {
    if (isPlaying) {
      stopTone();
      stopGroove();
      setIsPlaying(false);
    } else {
      const t = FREQUENCY_TRACKS[currentTrack];
      if (t.composed === 'funk') createGroove();
      else if (t.composed === 'ballad') createBallad();
      else createTone(t.frequency);
      setIsPlaying(true);
    }
  }, [isPlaying, currentTrack, createTone, stopTone, createGroove, createBallad, stopGroove]);

  // Handle track change
  const changeTrack = useCallback((index: number) => {
    setCurrentTrack(index);
    if (isPlaying) {
      stopTone();
      stopGroove();
      const t = FREQUENCY_TRACKS[index];
      if (t.composed === 'funk') createGroove();
      else if (t.composed === 'ballad') createBallad();
      else createTone(t.frequency);
    }
  }, [isPlaying, createTone, stopTone, createGroove, createBallad, stopGroove]);

  // Update volume
  useEffect(() => {
    if (gainNodeRef.current && audioContextRef.current) {
      const effectiveVolume = isMuted ? 0 : volume;
      gainNodeRef.current.gain.setValueAtTime(
        effectiveVolume * 0.5,
        audioContextRef.current.currentTime
      );
    }
  }, [volume, isMuted]);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      stopTone();
      stopGroove();
      if (audioContextRef.current) {
        audioContextRef.current.close();
      }
    };
  }, [stopTone, stopGroove]);

  const track = FREQUENCY_TRACKS[currentTrack];

  if (variant === 'shell') {
    return (
      <SoundControl
        tracks={FREQUENCY_TRACKS}
        current={currentTrack}
        playing={isPlaying}
        volume={volume}
        muted={isMuted}
        onToggle={togglePlay}
        onTrack={changeTrack}
        onVolume={setVolume}
        onMute={setIsMuted}
      />
    );
  }

  return (
    <div className={`music-player ${isExpanded ? 'expanded' : ''}`}>
      {/* Collapsed view */}
      <div className="player-header" onClick={() => setIsExpanded(!isExpanded)}>
        <div className="player-icon" style={{ color: track.color }}>
          <Music size={18} />
        </div>
        <div className="player-info">
          <span className="player-title">{track.name}</span>
          <span className="player-desc">{track.description}</span>
        </div>
        <div className="player-toggle">
          {isExpanded ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
        </div>
      </div>

      {/* Expanded controls */}
      {isExpanded && (
        <div className="player-controls">
          {/* Track selection */}
          <div className="track-list">
            {FREQUENCY_TRACKS.map((t, idx) => (
              <button
                key={t.frequency}
                className={`track-btn ${currentTrack === idx ? 'active' : ''}`}
                onClick={() => changeTrack(idx)}
                style={{
                  borderColor: currentTrack === idx ? t.color : 'transparent',
                  boxShadow: currentTrack === idx ? `0 0 10px ${t.color}40` : 'none'
                }}
              >
                <span className="track-freq" style={{ color: t.color }}>{t.name}</span>
                <span className="track-name">{t.description}</span>
              </button>
            ))}
          </div>

          {/* Playback controls */}
          <div className="playback-controls">
            <button
              className={`play-btn ${isPlaying ? 'playing' : ''}`}
              onClick={togglePlay}
              style={{
                background: isPlaying ? `linear-gradient(135deg, ${track.color}, ${track.color}80)` : undefined
              }}
            >
              {isPlaying ? <Pause size={20} /> : <Play size={20} />}
            </button>

            <div className="volume-control">
              <button className="mute-btn" onClick={() => setIsMuted(!isMuted)}>
                {isMuted ? <VolumeX size={16} /> : <Volume2 size={16} />}
              </button>
              <input
                type="range"
                min="0"
                max="1"
                step="0.01"
                value={volume}
                onChange={(e) => setVolume(parseFloat(e.target.value))}
                className="volume-slider"
                style={{
                  background: `linear-gradient(to right, ${track.color} 0%, ${track.color} ${volume * 100}%, rgba(255,255,255,0.1) ${volume * 100}%, rgba(255,255,255,0.1) 100%)`
                }}
              />
            </div>
          </div>

          {/* Frequency visualization */}
          {isPlaying && (
            <div className="freq-visualization">
              <div className="freq-wave" style={{ animationDuration: `${1 / track.frequency * 1000}s` }}>
                {[...Array(20)].map((_, i) => (
                  <div
                    key={i}
                    className="wave-bar"
                    style={{
                      backgroundColor: track.color,
                      animationDelay: `${i * 0.05}s`
                    }}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
