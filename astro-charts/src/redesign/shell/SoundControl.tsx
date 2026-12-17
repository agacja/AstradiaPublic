import { useEffect, useId, useRef, useState } from 'react';
import { Button, cn, gsap, Icon, reducedMotion, Sheet } from '../ui';

export interface SoundTrack {
  name: string;
  description: string;
}

interface SoundControlProps {
  tracks: SoundTrack[];
  current: number;
  playing: boolean;
  volume: number;
  muted: boolean;
  onToggle: () => void;
  onTrack: (index: number) => void;
  onVolume: (volume: number) => void;
  onMute: (muted: boolean) => void;
}

const REST = [
  [8, 12],
  [5.5, 14.5],
  [7, 13],
  [8.5, 11.5],
];

/** Four bars that move while a tone plays (attributes animate, so caps stay round). */
function Wave({ playing, size = 20 }: { playing: boolean; size?: number }) {
  const ref = useRef<SVGSVGElement>(null);
  useEffect(() => {
    const lines = ref.current?.querySelectorAll('line');
    if (!lines) return;
    gsap.killTweensOf(lines);
    lines.forEach((line, i) => {
      if (playing && !reducedMotion()) {
        gsap.to(line, { attr: { y1: 3.5 + i * 0.6, y2: 16.5 - i * 0.6 }, duration: 0.45 + i * 0.08, repeat: -1, yoyo: true, ease: 'sine.inOut', delay: i * 0.1 });
      } else {
        gsap.to(line, { attr: { y1: REST[i][0], y2: REST[i][1] }, duration: 0.3, ease: 'power2.out' });
      }
    });
  }, [playing]);
  return (
    <svg ref={ref} viewBox="0 0 20 20" width={size} height={size} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true">
      {REST.map(([y1, y2], i) => (
        <line key={i} x1={4 + i * 4} x2={4 + i * 4} y1={y1} y2={y2} />
      ))}
    </svg>
  );
}

function Panel({ tracks, current, playing, volume, muted, onToggle, onTrack, onVolume, onMute }: SoundControlProps) {
  const volumeId = useId();
  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center gap-4">
        <button
          type="button"
          onClick={onToggle}
          aria-label={playing ? 'Pause' : 'Play'}
          className="inline-flex size-14 shrink-0 items-center justify-center rounded-full bg-ink text-vellum transition-colors hover:bg-[#352c66]"
        >
          <Icon name={playing ? 'pause' : 'play'} size={22} />
        </button>
        <div className="flex min-w-0 flex-col">
          <p className="font-display text-[26px] leading-tight text-ink">{tracks[current].name}</p>
          <p className="text-[15px] text-ink-muted">{tracks[current].description}</p>
        </div>
      </div>
      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={() => onMute(!muted)}
          aria-label={muted ? 'Unmute' : 'Mute'}
          aria-pressed={muted}
          className="inline-flex size-9 items-center justify-center rounded-[10px] text-ink-2 hover:bg-mist"
        >
          <Icon name={muted ? 'muted' : 'volume'} size={20} />
        </button>
        <label htmlFor={volumeId} className="sr-only">
          Volume
        </label>
        <input
          id={volumeId}
          type="range"
          min={0}
          max={1}
          step={0.01}
          value={muted ? 0 : volume}
          onChange={(event) => {
            onMute(false);
            onVolume(parseFloat(event.target.value));
          }}
          className="h-2 flex-1 cursor-pointer accent-[#5646d1]"
        />
      </div>
      <div role="radiogroup" aria-label="Tones" className="flex flex-col gap-1">
        {tracks.map((track, i) => {
          const on = i === current;
          return (
            <button
              key={`${track.name}-${i}`}
              type="button"
              role="radio"
              aria-checked={on}
              onClick={() => onTrack(i)}
              className={cn('flex items-center gap-3 rounded-[12px] px-3 py-2.5 text-left transition-colors', on ? 'bg-violet-wash' : 'hover:bg-mist')}
            >
              <span aria-hidden="true" className={cn('size-2.5 shrink-0 rounded-full', on ? 'bg-violet' : 'border-[1.5px] border-[#b7aee0]')} />
              <span className="w-24 shrink-0 text-[15px] font-semibold tabular-nums text-ink">{track.name}</span>
              <span className="min-w-0 truncate text-[14px] text-ink-muted">{track.description}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}

/** The top bar's sound control: a small live waveform and the tone's name. */
export function SoundControl(props: SoundControlProps) {
  const [open, setOpen] = useState(false);
  const [phone, setPhone] = useState(() => window.matchMedia('(max-width: 767px)').matches);
  const wrap = useRef<HTMLDivElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const panelId = useId();

  useEffect(() => {
    const query = window.matchMedia('(max-width: 767px)');
    const update = () => setPhone(query.matches);
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  }, []);

  useEffect(() => {
    if (!open || phone) return;
    const onDown = (event: PointerEvent) => {
      if (!wrap.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setOpen(false);
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    if (pop.current && !reducedMotion()) gsap.fromTo(pop.current, { y: -8 }, { y: 0, duration: 0.3, ease: 'power2.out', clearProps: 'transform' });
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open, phone]);

  return (
    <div ref={wrap} className="relative">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={phone ? undefined : panelId}
        aria-label={`Sound: ${props.tracks[props.current].name}, ${props.playing ? 'playing' : 'off'}`}
        onClick={() => setOpen((value) => !value)}
        className={cn(
          'inline-flex min-h-11 items-center gap-2.5 rounded-[12px] px-3 text-[15px] font-semibold transition-colors',
          props.playing ? 'bg-violet-soft text-violet-deep' : 'text-ink-2 hover:bg-mist hover:text-ink',
        )}
      >
        <Wave playing={props.playing} />
        <span className="hidden tabular-nums md:inline">{props.tracks[props.current].name}</span>
      </button>
      {open && !phone && (
        <div ref={pop} id={panelId} role="dialog" aria-label="Sound" className="absolute right-0 top-[calc(100%+8px)] z-50 w-[360px] rounded-[22px] border border-line bg-vellum p-5 shadow-pop">
          <Panel {...props} />
        </div>
      )}
      {phone && (
        <Sheet open={open} onClose={() => setOpen(false)} title="Sound" footer={<Button onClick={() => setOpen(false)}>Done</Button>}>
          <Panel {...props} />
        </Sheet>
      )}
    </div>
  );
}
