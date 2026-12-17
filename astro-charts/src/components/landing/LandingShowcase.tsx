import { useRef, useState, type PointerEvent } from 'react';
import { ArrowLeft, ArrowRight, ChevronDown, Maximize2, Search, X } from 'lucide-react';
import { collections, deck, searchCollections } from './feature-deck';
import { DOORS, type Door } from './doors';

/** Both screenshots use the same full-resolution image in the preview and dialog. */
export function AppPreview({ door }: { door: Door }) {
  const { screenshot } = DOORS[door];
  const previewSrc = screenshot.src + '?v=board-2';
  const modal = useRef<HTMLDialogElement>(null);
  const viewport = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState(false);
  const title = door === 'life' ? 'Your day' : 'Signals';

  const showDetail = () => {
    // Start near the part of the screenshot discussed in the example.
    const box = viewport.current;
    if (!box) return;
    box.scrollLeft = box.scrollWidth * (door === 'life' ? .41 : .60) - box.clientWidth / 2;
    box.scrollTop = box.scrollHeight * (door === 'life' ? .52 : .75) - box.clientHeight / 2;
  };

  return (
    <>
      <button type="button" className="lv-browser" aria-haspopup="dialog"
        aria-label={'Enlarge preview. ' + screenshot.alt}
        onClick={() => {
          const fitScreen = window.innerWidth >= 1000;
          setFit(fitScreen);
          modal.current?.showModal();
          if (!fitScreen) requestAnimationFrame(showDetail);
        }}>
        <span className="lv-bar" aria-hidden="true">
          <i /><em>Example</em>{screenshot.address}<span>Enlarge <Maximize2 size={14} /></span>
        </span>
        <span className="lv-viewport" data-preview={door}>
          <img src={previewSrc} alt={screenshot.alt} width="2200" height={screenshot.height} />
        </span>
      </button>
      <dialog className="lv-zoom" ref={modal} aria-label={title + ' preview'}
        onClose={() => setFit(false)} onClick={e => { if (e.target === e.currentTarget) modal.current?.close(); }}>
        <div className="lv-zoom-bar">
          <strong>{title}</strong>
          <button type="button" onClick={() => {
            setFit(!fit);
            if (fit) requestAnimationFrame(showDetail);
          }}>{fit ? 'Zoom in' : 'Fit screen'}</button>
          <button type="button" onClick={() => modal.current?.close()}>Close <X size={17} aria-hidden /></button>
        </div>
        <div className="lv-pan" data-preview={door} data-fit={fit} tabIndex={0} role="region" aria-label="Scrollable preview" ref={viewport}>
          <img src={previewSrc} alt={screenshot.alt} width="2200" height={screenshot.height} />
        </div>
      </dialog>
    </>
  );
}

type Feature = typeof deck[number];
const number = (value: number) => String(value).padStart(2, '0');

export function ToolDeck({ door }: { door: Door }) {
  const [active, select] = useState(() => deck.find(card => card.id === (door === 'life' ? 'tarot' : 'signals'))!);
  const position = deck.indexOf(active);
  const previous = deck[(position + deck.length - 1) % deck.length];
  const next = deck[(position + 1) % deck.length];
  const topic = collections.find(group => group.cards.includes(active))!;
  const index = useRef<HTMLDialogElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState('');
  const search = useRef<HTMLInputElement>(null);
  const groups = searchCollections(query);
  const front = useRef<HTMLAnchorElement>(null);
  const gesture = useRef<{ id: number; x: number; y: number } | null>(null);
  const swiped = useRef(false);
  const [offset, setOffset] = useState(0);

  const show = (card: Feature, focus = false) => {
    select(card);
    if (focus) requestAnimationFrame(() => front.current?.focus({ preventScroll: true }));
  };

  function move(event: PointerEvent<HTMLDivElement>) {
    const start = gesture.current;
    if (!start || event.pointerId !== start.id) return;
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (!swiped.current) {
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 9) return;
      if (Math.abs(dx) <= Math.abs(dy)) { gesture.current = null; return; }
      swiped.current = true;
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    setOffset(Math.max(-85, Math.min(85, dx * 0.55)));
  }

  function end(event: PointerEvent<HTMLDivElement>) {
    const start = gesture.current;
    if (!start || event.pointerId !== start.id) return;
    gesture.current = null;
    setOffset(0);
    const dx = event.clientX - start.x;
    if (swiped.current && event.type === 'pointerup' && Math.abs(dx) > 40) {
      show(dx < 0 ? next : previous);
    }
  }

  return (
    <section id="tools" className="lv-tools" aria-labelledby="lv-tools-title">
      <div className="lv-wrap lv-showcase">
        <div className="lv-deck-bar">
          <h2 id="lv-tools-title">{DOORS[door].toolsTitle}</h2>
          <button type="button" aria-haspopup="dialog" onClick={() => {
            index.current?.showModal();
            index.current?.scrollTo(0, 0);
          }}>
            All {deck.length} features <ChevronDown size={16} aria-hidden />
          </button>
        </div>
        <div className="lv-topics" role="group" aria-label="Feature collections">
          {collections.map(group => (
            <button type="button" key={group.label} aria-pressed={group === topic}
              onClick={() => show(group.cards[0])}>{group.label}</button>
          ))}
        </div>
        <div ref={stage} className="lv-stage" role="group" aria-label="Browse features"
          onKeyDown={e => {
            if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
            e.preventDefault();
            show(e.key === 'ArrowLeft' ? previous : next, !!(e.target as Element).closest('.lv-deck'));
          }}>
          <button type="button" aria-label={'Previous feature, ' + previous.title}
            onClick={() => show(previous)}><ArrowLeft size={20} aria-hidden /></button>
          <div className="lv-deck"
            onDragStart={e => e.preventDefault()}
            onPointerDown={e => {
              if (!e.isPrimary || e.button !== 0) return;
              swiped.current = false;
              gesture.current = { id: e.pointerId, x: e.clientX, y: e.clientY };
            }}
            onPointerMove={move} onPointerUp={end} onPointerCancel={end} onLostPointerCapture={e => { if (e.target === e.currentTarget) end(e); }}
            onClickCapture={e => {
              if (swiped.current && e.detail) { e.preventDefault(); e.stopPropagation(); }
            }}>
            {[previous, active, next].map((card, i) => {
              const art = <img src={`/landing/cards/uniform-${card.art}.jpg`} draggable={false} alt=""
                width="720" height="1246" loading="lazy" />;
              return (
                <div key={card.id} data-position={['left', 'front', 'right'][i]}
                  style={i === 1 && offset ? { translate: offset + 'px', rotate: offset / 12 + 'deg', transition: 'none' } : undefined}>
                  {i === 1 ? (
                    <a ref={front} href={card.path} aria-label={card.action} draggable={false}>{art}</a>
                  ) : (
                    <button type="button" aria-label={'Preview ' + card.title}
                      onClick={e => show(card, e.detail === 0)}>{art}</button>
                  )}
                </div>
              );
            })}
          </div>
          <button type="button" aria-label={'Next feature, ' + next.title}
            onClick={() => show(next)}><ArrowRight size={20} aria-hidden /></button>
        </div>

        <div className="lv-tool-text" aria-live="polite" aria-atomic="true">
          <h3>{active.title}</h3>
          <p>{active.body}</p>
          <div className="lv-launch">
            <a className="lv-link" href={active.path}>{active.action} <ArrowRight size={19} aria-hidden /></a>
            <span>{active.access}</span>
          </div>
        </div>
        <div className="lv-options" role="group" aria-label={topic.label + ' features'}>
          {topic.cards.map(card => (
            <button type="button" key={card.id} aria-pressed={card === active} onClick={() => show(card)}>
              {card.title}
            </button>
          ))}
        </div>
        <div className="lv-progress" aria-hidden="true">
          {number(position + 1)} <span><i style={{ width: (position + 1) / deck.length * 100 + '%' }} /></span> {deck.length}
        </div>
        <dialog ref={index} className="lv-index" aria-labelledby="lv-index-title" onClose={() => setQuery('')}
          onClick={event => { if (event.target === event.currentTarget) index.current?.close(); }}>
          <div className="lv-dialog-head">
            <div className="lv-dialog-title">
              <h2 id="lv-index-title">Find a feature</h2>
              <button type="button" className="lv-close" aria-label="Close features" onClick={() => index.current?.close()}>
                <X size={20} aria-hidden />
              </button>
            </div>
            <div className="lv-find">
              <Search size={18} aria-hidden />
              <input ref={search} type="search" placeholder="Search by name, topic or plan" aria-label="Search features"
                value={query} onChange={event => { setQuery(event.target.value); index.current?.scrollTo(0, 0); }} />
              {query && <button type="button" aria-label="Clear search" onClick={() => {
                setQuery(''); index.current?.scrollTo(0, 0); search.current?.focus();
              }}><X size={17} aria-hidden /></button>}
            </div>
            <p role="status">{query.trim() ? groups.reduce((count, group) => count + group.cards.length, 0) + ' of ' + deck.length + ' · ' : ''}Choose a feature to preview it.</p>
          </div>
          <div className="lv-directory-grid">
            {groups.length === 0 && <p>Nothing matched. Try “tarot”, “chart” or “free”.</p>}
            {groups.map(group => <div key={group.label}>
              <h3>{group.label}</h3>
              {group.cards.map(card => (
                <button type="button" key={card.id} aria-pressed={card === active} aria-label={card.title}
                  aria-describedby={'access-' + card.id} onClick={() => {
                    index.current?.close();
                    show(card, true);
                    stage.current?.scrollIntoView({ block: 'center', behavior: 'instant' });
                  }}>
                  <span>{card.title}</span>
                  <small id={'access-' + card.id}>{card.access}</small>
                </button>
              ))}
            </div>)}
          </div>
        </dialog>
      </div>
    </section>
  );
}
