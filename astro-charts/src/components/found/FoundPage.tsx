import { useEffect, useState } from 'react';
import { pagesApi, type FoundPageData } from '../../utils/api';
import type { StoredBirthData } from '../../utils/birthData';
import type { TabType } from '../../redesign/shell/nav';
import { AssetLogo, Button, Card, Disclosure, Page, PageHeader, Panel, ScreenSkeleton, Section } from '../../redesign/ui';
import { PlanetGlyph, SignGlyph } from '../ui/Glyph';
import { BirthDataForm } from '../BirthDataForm';
import { isFoundPath } from './paths';

/** The page the server put into what it sent, if it is the one of this path. */
function sent(path: string): FoundPageData | null {
  try {
    const page = JSON.parse(document.getElementById('page')?.textContent ?? 'null') as FoundPageData | null;
    return page?.path === path ? page : null;
  } catch {
    return null;
  }
}
const currentPath = () => window.location.pathname.toLowerCase().replace(/\/+$/, '');

/** Screens that read a birth: their page asks for it right there. */
const READS_BIRTH = new Set<string>(['personal', 'astromap', 'chinese', 'birthcards', 'kabbalah', 'today', 'compare']);

/**
 * A page found by searching: what a calculator is, with its form, or the birth
 * chart of a market. Its text is the server's (pages.rs), which a search
 * engine has already read.
 */
export function FoundPage({ birthData, onBirth, onNavigate, onAsset, onPath }: {
  birthData: StoredBirthData | null;
  onBirth: (data: StoredBirthData) => Promise<void> | void;
  onNavigate: (tab: TabType) => void;
  /** To the signals of one market. */
  onAsset: (symbol: string) => void;
  /** To another page of these. */
  onPath: (path: string) => void;
}) {
  // The page is mounted anew for another path.
  const [path] = useState(currentPath);
  const [page, setPage] = useState<FoundPageData | null>(() => sent(path));
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (sent(path)) return;
    let live = true;
    pagesApi
      .get(path)
      .then((answer) => live && setPage(answer.page))
      .catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [path]);
  useEffect(() => {
    if (page) document.title = page.title.includes('Astradia') ? page.title : `${page.title} · Astradia`;
  }, [page]);

  if (failed) {
    return (
      <Page>
        <Panel data-settle className="flex flex-col items-start gap-5">
          <h1 className="font-display text-[34px] leading-[1.06] text-ink md:text-[52px]">This page did not load</h1>
          <Button icon="refresh" onClick={() => window.location.reload()}>Try again</Button>
        </Panel>
      </Page>
    );
  }
  if (!page) return <ScreenSkeleton />;

  const opens = (page.opens ?? 'today') as TabType;
  const asks = READS_BIRTH.has(opens);
  // A page that is a list is read for the list.
  const listFirst = !asks && !page.symbol;
  const groups = page.groups.map((group) => (
      <Section key={group.head} title={group.head}>
        <ul className="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 lg:grid-cols-3">
          {group.links.map((link) => (
            <li key={link.path}>
              <a
                href={link.path}
                onClick={(event) => {
                  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || !isFoundPath(link.path)) return;
                  event.preventDefault();
                  onPath(link.path);
                }}
                className="flex min-h-[64px] items-center gap-3 rounded-[18px] border border-line bg-vellum px-4 py-3 transition-colors hover:border-line-strong"
              >
                {link.symbol && <AssetLogo symbol={link.symbol} size={28} />}
                <span className="flex min-w-0 flex-col">
                  <span className="truncate text-[16px] font-semibold text-ink">{link.name}</span>
                  {link.note && <span className="truncate text-[14px] text-ink-muted">{link.note}</span>}
                </span>
              </a>
            </li>
          ))}
        </ul>
      </Section>
    ));
  return (
    <Page>
      <PageHeader
        title={
          page.symbol ? (
            <span className="flex items-center gap-4">
              <AssetLogo symbol={page.symbol} size={48} />
              {page.h1}
            </span>
          ) : (
            page.h1
          )
        }
        lead={page.lead}
      />

      {asks &&
        (birthData ? (
          <Panel data-settle className="flex flex-col items-start gap-5">
            <p className="max-w-[40ch] font-display text-[26px] leading-tight text-ink md:text-[32px]">Your birth details are already here.</p>
            <Button size="lg" onClick={() => onNavigate(opens)}>{page.button ?? 'Open'}</Button>
          </Panel>
        ) : (
          <Panel data-settle>
            <BirthDataForm
              finishLabel={page.button}
              onSubmit={async (data) => {
                await onBirth(data);
                onNavigate(opens);
              }}
            />
          </Panel>
        ))}
      {!asks && (
        <div data-settle className="-mt-6 md:-mt-10">
          <Button size="lg" onClick={() => (page.symbol ? onAsset(page.symbol) : onNavigate(opens))}>{page.button ?? 'Open'}</Button>
        </div>
      )}

      {listFirst && groups}

      {page.sky.length > 0 && (
        <Section title="The sky of that day" description="In which sign each planet stood.">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            {page.sky.map((at) => (
              <Card key={at.planet} className="flex items-start gap-4">
                <PlanetGlyph name={at.planet} size={28} title="" className="mt-1 shrink-0 text-violet-ink" />
                <div className="flex min-w-0 flex-col gap-1">
                  <h3 className="flex items-center gap-2 font-display text-[22px] leading-tight text-ink">
                    {at.planet} in {at.sign}
                    <SignGlyph sign={at.sign} size={18} title="" className="text-ink-muted" />
                  </h3>
                  {at.text && <p className="text-[16px] leading-relaxed text-ink-2">{at.text}</p>}
                </div>
              </Card>
            ))}
          </div>
        </Section>
      )}

      {page.sections.map((section) => (
        <Section key={section.head} title={section.head}>
          <div className="flex max-w-[68ch] flex-col gap-4">
            {section.text.map((text) => (
              <p key={text} className="text-[17px] leading-relaxed text-ink-2">{text}</p>
            ))}
          </div>
        </Section>
      ))}

      {page.faq.length > 0 && (
        <Section title="Questions">
          <div className="flex flex-col gap-3">
            {page.faq.map((f) => (
              <Disclosure key={f.q} title={f.q}>
                <p className="max-w-[68ch] text-[17px] leading-relaxed text-ink-2">{f.a}</p>
              </Disclosure>
            ))}
          </div>
        </Section>
      )}

      {!listFirst && groups}
    </Page>
  );
}
