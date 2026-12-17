import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button, cn, gsap, Icon, IconButton, reducedMotion, Sheet, Skeleton, ScreenSkeleton } from '../ui';
import { planFor } from '../../utils/feature-access';
import { opens, PLAN_NAME, type Plan } from '../../utils/plans';
import { findTools, groupOf, itemOf, NAV_GROUPS, PHONE_TABS, SHORTCUTS, type NavItem, type TabType } from './nav';

export interface ShellAccount {
  isAuthenticated: boolean;
  /** What the membership opens. `null` without one. */
  plan: Plan | null;
  email?: string;
  wallet?: string;
  daysRemaining: number | null;
  /** Whether the membership is paid for again by itself. */
  renews: boolean;
  onSignIn: () => void;
  onLogout: () => void;
  onUpgrade: () => void;
}

interface AppShellProps {
  active: TabType;
  onNavigate: (tab: TabType) => void;
  account: ShellAccount;
  /** The top bar's sound control (MusicPlayer variant="shell"). */
  sound: ReactNode;
  /** A notice above the page (membership ending soon). */
  banner?: ReactNode;
  children: ReactNode;
}

/* ─── Pieces ─────────────────────────────────────────────────────────────── */

/** The plan a screen is part of, for a member who has not got it. */
function planMissing(tab: TabType, has: Plan | null): Plan | null {
  const needs = planFor(tab);
  return needs && !opens(has, needs) ? needs : null;
}

function NavButton({ item, active, needs, onNavigate, compact }: { item: NavItem; active: boolean; needs: Plan | null; onNavigate: (tab: TabType) => void; compact?: boolean }) {
  return (
    <button
      type="button"
      onClick={() => onNavigate(item.id)}
      aria-current={active ? 'page' : undefined}
      className={cn(
        'flex w-full items-center gap-3 rounded-[12px] px-3 text-left transition-colors duration-200',
        compact ? 'min-h-12 scroll-mt-20 text-[15px]' : 'min-h-[42px] py-1.5 text-[15px]',
        active ? 'bg-vellum font-semibold text-ink shadow-[0_1px_4px_#2415520a]' : 'text-ink-soft hover:bg-haze/70 hover:text-ink',
      )}
    >
      <Icon name={item.icon} spark={active} className={active ? 'text-ink' : 'text-ink-2'} />
      <span className="min-w-0 flex-1 leading-snug">{needs && !compact ? item.short ?? item.label : item.label}</span>
      {needs && <span className="text-[12px] font-semibold text-gold-ink">{PLAN_NAME[needs]}</span>}
    </button>
  );
}

type ToolProps = Pick<AppShellProps, 'active' | 'account' | 'onNavigate'>;

function SidebarTools({ active, account, onNavigate }: ToolProps) {
  const current = SHORTCUTS.includes(active) ? undefined : groupOf(active)?.id;
  const [expanded, setExpanded] = useState(current);
  const nav = useRef<HTMLElement>(null);

  useEffect(() => {
    // Search, deep links and browser history can all change the active page.
    const frame = requestAnimationFrame(() => {
      const list = nav.current?.parentElement;
      const link = nav.current?.querySelector('[aria-current="page"]');
      if (!list || !link) return;
      const box = list.getBoundingClientRect();
      const row = link.getBoundingClientRect();
      if (row.top < box.top || row.bottom > box.bottom) list.scrollTop += row.top - box.top - 56;
    });
    return () => cancelAnimationFrame(frame);
  }, [active, current]);

  const link = (item: NavItem) => (
    <NavButton key={item.id} item={item} active={item.id === active}
      needs={planMissing(item.id, account.plan)} onNavigate={onNavigate} />
  );

  return (
    <nav ref={nav} aria-label="Main" className="flex flex-col gap-3">
      <div>{SHORTCUTS.map(tab => link(itemOf(tab)!))}</div>
      <div className="border-t border-line-strong/60 pt-3">
        {NAV_GROUPS.map(group => {
          const items = group.items.filter(item => !SHORTCUTS.includes(item.id));
          const open = expanded === group.id;
          return (
            <div key={group.id}>
              <button type="button" aria-expanded={open} aria-controls={'nav-' + group.id}
                title={items.map(item => item.label).join(' · ')}
                onClick={event => {
                  const button = event.currentTarget;
                  setExpanded(open ? undefined : group.id);
                  if (!open) requestAnimationFrame(() => {
                    const list = nav.current?.parentElement;
                    if (!list || !button.parentElement) return;
                    const rect = button.parentElement.getBoundingClientRect();
                    const bounds = list.getBoundingClientRect();
                    list.scrollTop += Math.min(rect.top - bounds.top, Math.max(0, rect.bottom - bounds.bottom));
                  });
                }}
                className={cn('flex min-h-[42px] w-full items-center gap-3 rounded-xl px-3 text-left text-[15px] hover:bg-haze/70',
                  current === group.id ? 'font-semibold text-violet-deep' : 'text-ink-soft')}>
                <Icon name={items[0].icon} spark={current === group.id} />
                <span className="flex-1">{group.more ?? group.label}</span>
                <Icon name="chevronDown" size={16} className="rd-chev text-ink-muted" />
              </button>
              <div id={'nav-' + group.id} hidden={!open} className="ml-5 border-l border-line-strong pl-1">
                {items.map(link)}
              </div>
            </div>
          );
        })}
      </div>
    </nav>
  );
}

function ToolFinder({ active, account, onNavigate, focusSearch }: ToolProps & { focusSearch: boolean }) {
  const [query, setQuery] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const groups = findTools(query);
  const matches = groups.flatMap(group => group.items);
  return (
    <div className="flex flex-col gap-4">
      <div className="sticky -top-2 z-10 bg-vellum py-2">
        <div className="flex items-center gap-2 rounded-[14px] border border-line-strong bg-paper px-3 text-ink-2 focus-within:border-violet focus-within:ring-2 focus-within:ring-violet/20">
          <Icon name="search" size={19} />
          <input ref={input} data-autofocus={focusSearch ? '' : undefined} value={query} type="text"
            onChange={event => setQuery(event.target.value)} aria-label="Search tools" placeholder="Search charts, tarot, signals…"
            className="min-h-12 min-w-0 flex-1 bg-transparent text-[16px] text-ink placeholder:text-ink-muted focus-visible:outline-none"
            onKeyDown={event => {
              if (event.key === 'Enter' && matches.length === 1 && !event.nativeEvent.isComposing) {
                // Closing the sheet restores focus. Don't also activate the old button.
                event.preventDefault();
                onNavigate(matches[0].id);
              }
            }} />
          {query && <IconButton icon="close" label="Clear search" onClick={() => { setQuery(''); input.current?.focus(); }} />}
        </div>
      </div>
      <nav aria-label="All tools" className="flex flex-col gap-4">
        {groups.length === 0 && <p role="status" className="pb-6 text-ink-muted">No matches. Try “chart”, “calendar” or “markets”.</p>}
        {groups.map(group => (
          <section key={group.id}>
            <h3 className="mx-3 mb-1 border-b border-line pb-2 text-[14px] font-semibold text-ink-muted">{group.label}</h3>
            <div className="grid gap-x-4 sm:grid-cols-2">
              {group.items.map(item => (
                <NavButton key={item.id} item={item} active={item.id === active}
                  needs={planMissing(item.id, account.plan)} onNavigate={onNavigate} compact />
              ))}
            </div>
          </section>
        ))}
      </nav>
      {!query.trim() && <MembershipCard account={account} />}
    </div>
  );
}

/** The membership card: Sirius over the mountains, the app's own night sky. */
function MembershipCard({ account }: { account: ShellAccount }) {
  const days = account.daysRemaining;
  const left = days === null ? 'Active' : `${account.renews ? 'Renews' : 'Ends'} ${days === 0 ? 'today' : days === 1 ? 'tomorrow' : `in ${days} days`}`;
  return (
    <button
      type="button"
      onClick={account.onUpgrade}
      className="rd-night group relative flex w-full flex-col items-start gap-1 overflow-hidden rounded-[16px] bg-night px-4 py-3 text-left text-night-ink"
    >
      <img src="/sirius-logo.jpeg" alt="" aria-hidden="true" className="absolute inset-0 size-full object-cover object-[50%_40%] opacity-70 transition-opacity duration-300 group-hover:opacity-85" />
      <span aria-hidden="true" className="absolute inset-0 bg-[linear-gradient(180deg,rgb(27_21_51_/_0.05)_0%,rgb(27_21_51_/_0.78)_72%)]" />
      <span className="relative font-display text-[22px] leading-tight">{account.plan ? `Astradia ${PLAN_NAME[account.plan]}` : 'Free plan'}</span>
      <span className="relative text-[14px] text-night-ink-2">{account.plan ? left : 'See the plans'}</span>
    </button>
  );
}

function initialOf(email?: string) {
  return (email?.trim()[0] ?? 'A').toUpperCase();
}

function AccountPanel({ account, onDone }: { account: ShellAccount; onDone?: () => void }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    if (!account.wallet) return;
    try {
      await navigator.clipboard.writeText(account.wallet);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      /* clipboard refused: the address stays selectable below */
    }
  };
  if (!account.isAuthenticated) {
    return (
      <div className="flex flex-col gap-4">
        <p className="text-[16px] leading-relaxed text-ink-2">Sign in to keep your chart and your friends on every device.</p>
        <Button onClick={() => { onDone?.(); account.onSignIn(); }}>Sign in or create an account</Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center gap-3">
        <span aria-hidden="true" className="inline-flex size-11 items-center justify-center rounded-full bg-violet-soft font-display text-[20px] text-violet-deep">
          {initialOf(account.email)}
        </span>
        <div className="flex min-w-0 flex-col">
          <p className="truncate text-[16px] font-semibold text-ink">{account.email}</p>
          <p className="text-[14px] text-ink-muted">{account.plan ? `Astradia ${PLAN_NAME[account.plan]}` : 'Free plan'}</p>
        </div>
      </div>
      {account.wallet && (
        <div className="flex flex-col gap-1.5">
          <p className="text-[14px] font-semibold text-ink">Trading wallet</p>
          <div className="flex items-center gap-2 rounded-[12px] bg-mist px-3 py-2">
            <code className="min-w-0 flex-1 select-all truncate text-[13px] text-ink-2">{account.wallet}</code>
            <IconButton icon={copied ? 'check' : 'copy'} label={copied ? 'Copied' : 'Copy the address'} size="sm" onClick={copy} />
          </div>
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        <Button variant="quiet" icon="refresh" onClick={() => window.location.reload()}>
          Reload
        </Button>
        <Button variant="quiet" icon="logout" onClick={() => { onDone?.(); account.onLogout(); }}>
          Log out
        </Button>
      </div>
    </div>
  );
}

/** The account row at the foot of the sidebar, with its menu above it. */
function AccountRow({ account }: { account: ShellAccount }) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (event: PointerEvent) => !wrap.current?.contains(event.target as Node) && setOpen(false);
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setOpen(false);
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    if (pop.current && !reducedMotion()) gsap.fromTo(pop.current, { y: 8, opacity: 0.4 }, { y: 0, opacity: 1, duration: 0.28, ease: 'power2.out', clearProps: 'transform,opacity' });
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);
  return (
    <div ref={wrap} className="relative">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
        className="flex w-full items-center gap-3 rounded-[14px] px-2 py-2 text-left transition-colors hover:bg-haze/70"
      >
        <span aria-hidden="true" className="inline-flex size-9 shrink-0 items-center justify-center rounded-full bg-vellum font-display text-[17px] text-violet-deep">
          {account.isAuthenticated ? initialOf(account.email) : <Icon name="user" size={18} />}
        </span>
        <span className="min-w-0 flex-1 truncate text-[14.5px] font-semibold text-ink">{account.isAuthenticated ? account.email : 'Sign in'}</span>
        <Icon name="chevronUp" size={18} className="rd-chev text-ink-muted" />
      </button>
      {open && (
        <div ref={pop} role="dialog" aria-label="Account" className="absolute bottom-[calc(100%+8px)] left-0 z-50 w-[300px] rounded-[22px] border border-line bg-vellum p-5 shadow-pop">
          <AccountPanel account={account} onDone={() => setOpen(false)} />
        </div>
      )}
    </div>
  );
}

/** On phones, the pages of a multi-page group sit in a row under the top bar. */
function GroupSwitcher({ active, onNavigate }: { active: TabType; onNavigate: (tab: TabType) => void }) {
  const group = groupOf(active);
  const strip = useRef<HTMLElement>(null);
  useEffect(() => {
    const row = strip.current;
    const selected = row?.querySelector('[aria-current="page"]');
    if (!row || !selected) return;
    const center = () => {
      const box = selected.getBoundingClientRect();
      row.scrollLeft += box.left - row.getBoundingClientRect().left - (row.clientWidth - box.width) / 2;
    };
    const observer = new ResizeObserver(center);
    observer.observe(row);
    return () => observer.disconnect();
  }, [active]);
  if (!group || group.items.length < 2) return null;
  return (
    <nav ref={strip} aria-label={group.label} className="rd-noscrollbar -mx-4 mb-5 flex gap-5 overflow-x-auto border-b border-line px-4 [mask-image:linear-gradient(to_right,transparent,#000_15px,#000_calc(100%_-_15px),transparent)] sm:-mx-6 sm:px-6 lg:hidden">
      {group.items.map((item) => {
        const on = item.id === active;
        return (
          <button
            key={item.id}
            type="button"
            aria-current={on ? 'page' : undefined}
            onClick={() => onNavigate(item.id)}
            className={cn(
              'inline-flex min-h-11 shrink-0 items-center gap-1.5 border-b-2 text-[14.5px] transition-colors',
              on ? 'border-violet-ink font-semibold text-ink' : 'border-transparent text-ink-2 hover:text-ink',
            )}
          >
            <Icon name={item.icon} size={18} spark={on} />
            {item.label}
          </button>
        );
      })}
    </nav>
  );
}

/* ─── The shell ──────────────────────────────────────────────────────────── */

export function AppShell({ active, onNavigate, account, sound, banner, children }: AppShellProps) {
  const [directory, setDirectory] = useState<'search' | 'more' | null>(null);
  const moreOpen = directory !== null;
  useEffect(() => {
    const shortcut = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'k') return;
      if (e.defaultPrevented || document.querySelector('dialog[open], [role="dialog"]')) return;
      if ((e.target as HTMLElement)?.closest?.('input, textarea, select, [contenteditable]')) return;
      e.preventDefault();
      setDirectory('search');
    };
    document.addEventListener('keydown', shortcut);
    return () => document.removeEventListener('keydown', shortcut);
  }, []);
  const [accountOpen, setAccountOpen] = useState(false);
  const [scrolled, setScrolled] = useState(false);
  const [navHidden, setNavHidden] = useState(() => {
    try {
      return localStorage.getItem('astradia_nav_open') === '0';
    } catch {
      return false;
    }
  });
  const toggleNav = () =>
    setNavHidden((hidden) => {
      try {
        localStorage.setItem('astradia_nav_open', hidden ? '1' : '0');
      } catch {
        /* storage may be disabled */
      }
      return !hidden;
    });
  const group = groupOf(active);
  const item = itemOf(active);

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 4);
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  const go = (tab: TabType) => {
    setDirectory(null);
    onNavigate(tab);
  };

  const currentTab = PHONE_TABS.find(tab => group && groupOf(tab) === group);
  const moreActive = !currentTab;

  return (
    <div className={cn('rd-app min-h-screen bg-paper lg:grid', navHidden ? 'lg:grid-cols-[minmax(0,1fr)]' : 'lg:grid-cols-[276px_minmax(0,1fr)]')}>
      {/* Sidebar (wide screens) */}
      <aside className={cn('sticky top-0 z-30 hidden h-dvh flex-col gap-4 border-r border-line bg-mist px-4 pb-3 pt-4', !navHidden && 'lg:flex')}>
        <button type="button" onClick={() => onNavigate('today')} aria-label="Astradia home"
          className="flex min-h-11 items-center gap-3 px-2 font-display text-[29px] leading-none text-ink">
          <img src="/sirius-logo.jpeg" alt="" width="34" height="34" className="rounded-[11px]" />
          Astradia
        </button>
        <div className="rd-scroll -mx-1 min-h-0 flex-1 overflow-y-auto px-1">
          <SidebarTools key={active} active={active} account={account} onNavigate={onNavigate} />
        </div>
        <div className="flex flex-col gap-1.5">
          <MembershipCard account={account} />
          <AccountRow account={account} />
        </div>
      </aside>

      <div className="flex min-w-0 flex-col">
        {/* Top bar */}
        <header
          className={cn(
            'sticky top-0 z-40 flex min-h-[60px] items-center justify-between gap-2 bg-paper px-4 pt-[env(safe-area-inset-top)] transition-shadow sm:px-6 lg:px-12',
            scrolled && 'shadow-[0_1px_0_var(--color-line)]',
          )}
        >
          <button type="button" onClick={() => onNavigate('today')} aria-label="Astradia home"
            className="flex min-h-11 items-center gap-2 font-display text-[25px] leading-none text-ink lg:hidden">
            <img src="/sirius-logo.jpeg" alt="" width="28" height="28" className="hidden rounded-[9px] min-[370px]:block" />
            Astradia
          </button>
          <div className="hidden min-w-0 items-center gap-3 lg:flex">
            <IconButton icon="sidebar" label={navHidden ? 'Show the menu' : 'Hide the menu'} aria-expanded={!navHidden} onClick={toggleNav} className="-ml-3" />
            {navHidden && <p className="font-display text-[27px] leading-none text-ink">Astradia</p>}
          <p className="flex min-w-0 items-center gap-2 text-[15px]">
            {group && <span className="text-ink-muted">{group.label}</span>}
            {group && <Icon name="chevronRight" size={16} className="text-[#a79fcb]" />}
            <span className="truncate font-semibold text-ink">{active === 'upgrade' ? 'Membership' : active === 'with' ? 'Compare charts' : item?.label}</span>
          </p>
          </div>
          <div className="flex shrink-0 items-center gap-0.5 sm:gap-1.5">
            <button type="button" aria-label="Search tools" aria-keyshortcuts="Meta+k Control+k" aria-haspopup="dialog"
              onClick={() => setDirectory('search')}
              className="inline-flex min-h-11 min-w-11 items-center justify-center gap-2 rounded-xl text-[14px] text-ink-2 hover:bg-haze lg:mr-2 lg:min-h-10 lg:border lg:border-line-strong lg:bg-vellum lg:px-3">
              <Icon name="search" size={18} />
              <span className="hidden lg:inline">Search tools</span>
              <kbd className="ml-6 hidden font-sans text-[13px] text-ink-muted xl:inline" aria-hidden="true">
                {/Mac|iPhone|iPad/.test(navigator.platform) ? '⌘ K' : 'Ctrl K'}
              </kbd>
            </button>
            {sound}
            {!account.plan && (
              <Button variant="quiet" size="sm" icon="crown" onClick={account.onUpgrade} className="hidden sm:inline-flex">
                Upgrade
              </Button>
            )}
            <IconButton icon="user" label="Account" onClick={() => setAccountOpen(true)} className="lg:hidden" />
          </div>
        </header>

        <main className="min-w-0 flex-1 px-4 pb-[calc(112px+env(safe-area-inset-bottom))] pt-0 sm:px-6 lg:px-12 lg:pb-14 lg:pt-6">
          {banner}
          <GroupSwitcher active={active} onNavigate={onNavigate} />
          {children}
          <p className="mx-auto mt-5 max-w-[1120px] text-[13px] text-ink-muted">For entertainment and educational purposes only. Not financial advice.</p>
        </main>
      </div>

      {/* Tab bar (phones and tablets) */}
      <nav
        aria-label="Main"
        className="fixed inset-x-0 bottom-0 z-40 grid grid-cols-5 gap-1 border-t border-line bg-vellum px-2 pb-[max(10px,env(safe-area-inset-bottom))] pt-1.5 lg:hidden"
      >
        {PHONE_TABS.map((tab) => {
          const navItem = itemOf(tab)!;
          const on = tab === currentTab;
          return (
            <button
              key={tab}
              type="button"
              aria-current={on ? (active === tab ? 'page' : 'location') : undefined}
              onClick={() => onNavigate(tab)}
              className={cn('flex min-h-[54px] flex-col items-center justify-center gap-1 rounded-[12px] text-[12px] font-semibold transition-colors', on ? 'bg-violet-wash text-violet-deep' : 'text-ink-muted')}
            >
              <Icon name={navItem.icon} size={24} spark={on} />
              {navItem.short ?? navItem.label}
            </button>
          );
        })}
        <button
          type="button"
          aria-expanded={moreOpen}
          aria-current={moreActive ? 'location' : undefined}
          onClick={() => setDirectory('more')}
          className={cn('flex min-h-[54px] flex-col items-center justify-center gap-1 rounded-[12px] text-[12px] font-semibold transition-colors', moreActive ? 'bg-violet-wash text-violet-deep' : 'text-ink-muted')}
        >
          <Icon name="more" size={24} spark={moreActive} />
          More
        </button>
      </nav>

      <Sheet open={moreOpen} onClose={() => setDirectory(null)} title="All tools" size="lg" anchorSearch>
        <ToolFinder active={active} account={{ ...account, onUpgrade: () => go('upgrade') }} onNavigate={go} focusSearch={directory === 'search'} />
      </Sheet>
      <Sheet open={accountOpen} onClose={() => setAccountOpen(false)} title="Account">
        <AccountPanel account={account} onDone={() => setAccountOpen(false)} />
      </Sheet>
    </div>
  );
}

/** What the app shows while it checks the sign-in: the shell, already in place. */
export function ShellSkeleton() {
  return (
    <div className="rd-app min-h-screen bg-paper lg:grid lg:grid-cols-[276px_minmax(0,1fr)]">
      <aside aria-hidden="true" className="sticky top-0 hidden h-dvh flex-col gap-6 overflow-hidden bg-mist px-7 pt-5 lg:flex">
        <p className="flex min-h-11 items-center gap-3 font-display text-[29px] leading-none text-ink"><img src="/sirius-logo.jpeg" alt="" width="34" height="34" className="rounded-[11px]" />Astradia</p>
        {[5, 6].map((rows, g) => (
          <div key={g} className="flex flex-col gap-3">
            <Skeleton className="h-3 w-20" />
            {Array.from({ length: rows }, (_, i) => (
              <Skeleton key={i} className="h-4 w-[70%]" />
            ))}
          </div>
        ))}
      </aside>
      <div className="flex min-w-0 flex-col">
        <div className="flex min-h-16 items-center px-4 sm:px-6 lg:px-12">
          <p aria-hidden="true"
            className="flex min-h-11 items-center gap-2 font-display text-[25px] leading-none text-ink lg:hidden">
            <img src="/sirius-logo.jpeg" alt="" width="28" height="28" className="hidden rounded-[9px] min-[370px]:block" />
            Astradia
          </p>
        </div>
        <main className="px-4 pt-4 sm:px-6 lg:px-12 lg:pt-8">
          <ScreenSkeleton label="Opening Astradia" />
        </main>
      </div>
    </div>
  );
}
