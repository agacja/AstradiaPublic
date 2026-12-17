// ═══════════════════════════════════════════════════════════════════════════
// A DAY FOR A PLAN — the calendar's filter. The member says what they are
// planning (a date, a hard talk, a trip) and, if they like, with which
// friends. The month then shows which days suit it, the best first, with the
// hours of each. The reading is the server's: this file asks for nothing
// itself and only shows what the calendar hands it.
// ═══════════════════════════════════════════════════════════════════════════
import { useEffect, useId, useMemo, useState } from 'react';
import { socialApi, type DayGrade, type DayPlan, type PickedDay, type PickedMonth } from '../utils/api';
import { GRADE, MOST_FRIENDS, PLANS, hoursText, saveEvent, togetherText, type PlanFriend } from '../utils/day-plans';
import { Button, Collapse, Icon, Mark, NightPanel, Panel, Sheet, SkeletonText, cn, type IconName } from '../redesign/ui';

const noonOf = (date: string) => new Date(`${date}T12:00:00Z`);
const longDate = (date: string) => noonOf(date).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
const nearDate = (date: string) => noonOf(date).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' });

/** A day's place among the month's best, in a small disc. */
export function RankBadge({ rank, large }: { rank: number; large?: boolean }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        'inline-grid shrink-0 place-items-center rounded-full bg-ink font-bold tabular-nums leading-none text-vellum',
        large ? 'size-[24px] text-[14px]' : 'size-[15px] text-[10px] sm:size-[17px] sm:text-[11px]',
      )}
    >
      {rank}
    </span>
  );
}

/** The picture of each plan. */
const PLAN_ICON: Readonly<Record<DayPlan, IconName>> = {
  date: 'love',
  talk: 'bubble',
  ask: 'career',
  trip: 'sail',
  start: 'sprout',
  sign: 'pen',
  party: 'popper',
  wedding: 'ring',
  rest: 'cup',
};

/** A plan's picture on its ground: soft violet for the one chosen. */
function PlanIcon({ icon, on, large }: { icon: IconName; on?: boolean; large?: boolean }) {
  return (
    <span
      className={cn(
        'grid shrink-0 place-items-center',
        large ? 'size-[52px] rounded-[16px]' : 'size-11 rounded-[13px]',
        on ? 'bg-violet-soft text-violet-deep' : 'bg-mist text-ink-2',
      )}
    >
      <Icon name={icon} size={large ? 26 : 22} spark={on} />
    </span>
  );
}

/** A plan on offer: its picture, its name and what it is for. */
function PlanOption({ icon, name, about, on, onChoose }: { icon: IconName; name: string; about: string; on: boolean; onChoose: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onClick={onChoose}
      className={cn(
        'flex min-h-[68px] min-w-0 items-center gap-3 rounded-[16px] border px-3 py-2.5 text-left transition-colors duration-200',
        on ? 'border-violet bg-violet-wash' : 'border-line bg-vellum hover:border-[#c4b9ec]',
      )}
    >
      <PlanIcon icon={icon} on={on} />
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="text-[16px] font-semibold leading-tight text-ink">{name}</span>
        <span className="text-[14px] leading-snug text-ink-2">{about}</span>
      </span>
      {on && <Icon name="check" size={18} className="text-violet-ink" />}
    </button>
  );
}

/**
 * The calendar's filter, as a card that opens: closed it asks, or shows the
 * plan chosen, and open it lists the plans. With one chosen, who it is planned
 * with stays in view under it.
 */
export function PlanPicker({ plan, onPlan, company, onCompany, reaches, western }: {
  plan: DayPlan | null;
  onPlan: (plan: DayPlan | null) => void;
  company: readonly PlanFriend[];
  onCompany: (friends: PlanFriend[]) => void;
  /** Whether the month on show is one a plan can be read for. */
  reaches: boolean;
  /** Whether the calendar on show is the Western one, which a plan is read with. */
  western: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const id = useId();
  const chosen = PLANS.find((p) => p.id === plan);
  const withWhom = company.length === 0 ? 'Just you' : company.length === 1 ? `You and ${company[0].nick}` : `You and ${company.length} friends`;
  const choose = (next: DayPlan | null) => {
    onPlan(next);
    setOpen(false);
  };

  return (
    <Panel className="flex flex-col p-0 md:p-0">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen((value) => !value)}
        className="flex w-full items-center gap-4 rounded-[26px] p-5 text-left md:rounded-[32px] md:px-7 md:py-6"
      >
        {chosen && <PlanIcon icon={PLAN_ICON[chosen.id]} on large />}
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="font-display text-[22px] leading-tight text-ink md:text-[24px]">{chosen ? chosen.name : 'Planning something?'}</span>
          <span className="text-[15px] leading-snug text-ink-2">{chosen ? chosen.about : 'See which days suit it, for you or with friends.'}</span>
          {!chosen && !western && <span className="text-[14px] leading-snug text-ink-muted">Plans use the Western calendar.</span>}
        </span>
        <span className="grid size-10 shrink-0 place-items-center rounded-full bg-violet-soft text-violet-deep">
          <Icon name={open ? 'chevronUp' : 'chevronDown'} size={18} />
        </span>
      </button>
      <Collapse open={open} id={id}>
        <div role="radiogroup" aria-label="What you are planning" className="grid gap-2 px-5 pb-5 sm:grid-cols-2 md:px-7 md:pb-6 lg:grid-cols-3">
          {chosen && <PlanOption icon="close" name="No plan" about="The month as it usually reads." on={false} onChoose={() => choose(null)} />}
          {PLANS.map((p) => (
            <PlanOption key={p.id} icon={PLAN_ICON[p.id]} name={p.name} about={p.about} on={p.id === plan} onChoose={() => choose(p.id)} />
          ))}
        </div>
      </Collapse>
      {chosen && (
        <div className="mx-5 flex flex-wrap items-center justify-between gap-x-6 gap-y-2 border-t border-line py-4 md:mx-7">
          {reaches ? (
            <>
              <p className="flex items-center gap-2.5 text-[15px] text-ink-2">
                <span className="grid size-8 shrink-0 place-items-center rounded-full bg-mist text-ink-muted">
                  <Icon name={company.length ? 'friends' : 'user'} size={16} />
                </span>
                {withWhom}
              </p>
              {company.length ? (
                <Button variant="text" size="sm" onClick={() => setChoosing(true)}>Change</Button>
              ) : (
                <Button variant="quiet" size="sm" icon="plus" onClick={() => setChoosing(true)}>Add friends</Button>
              )}
            </>
          ) : (
            <p className="text-[15px] leading-relaxed text-ink-muted">A plan looks ahead, from this month to a year on.</p>
          )}
        </div>
      )}
      {choosing && <CompanySheet company={company} onClose={() => setChoosing(false)} onDone={onCompany} />}
    </Panel>
  );
}

/**
 * The friends a day can be chosen with: those who have agreed with the member
 * to compare charts, since a day for two is read from both.
 */
function CompanySheet({ company, onClose, onDone }: {
  company: readonly PlanFriend[];
  onClose: () => void;
  onDone: (friends: PlanFriend[]) => void;
}) {
  const [friends, setFriends] = useState<PlanFriend[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(() => new Set(company.map((f) => f.id)));

  useEffect(() => {
    let current = true;
    socialApi.getFriends()
      .then((answer) => {
        if (!current) return;
        setFailed(false);
        setFriends(answer.friends.accepted.filter((f) => f.synastry === 'accepted').map((f) => ({ id: f.userId, nick: f.nick, avatar: f.avatar })));
      })
      .catch(() => {
        if (current) setFailed(true);
      });
    return () => { current = false; };
  }, [attempt]);

  const toggle = (id: string) => {
    setChosen((before) => {
      const next = new Set(before);
      if (next.has(id)) next.delete(id);
      else if (next.size < MOST_FRIENDS) next.add(id);
      return next;
    });
  };

  return (
    <Sheet
      open
      onClose={onClose}
      title="Plan with friends"
      description={`Up to ${MOST_FRIENDS} friends. A friend shows here once you both accept comparing charts.`}
      footer={(
        <>
          <Button variant="quiet" onClick={onClose}>Cancel</Button>
          <Button
            disabled={!friends}
            onClick={() => {
              onDone((friends ?? []).filter((f) => chosen.has(f.id)));
              onClose();
            }}
          >
            Done
          </Button>
        </>
      )}
    >
      {failed ? (
        <div className="flex flex-col items-start gap-3 py-2">
          <p className="text-[16px] leading-relaxed text-ink-2">Your friends did not load.</p>
          <Button variant="quiet" size="sm" icon="refresh" onClick={() => { setFailed(false); setAttempt((n) => n + 1); }}>Try again</Button>
        </div>
      ) : !friends ? (
        <SkeletonText lines={3} />
      ) : friends.length === 0 ? (
        <div className="flex flex-col gap-1.5 py-2">
          <p className="text-[17px] font-semibold text-ink">No one to plan with yet</p>
          <p className="text-[16px] leading-relaxed text-ink-2">Open a friend's page and ask to compare charts. Once they accept, you can choose a day together here.</p>
        </div>
      ) : (
        <ul className="flex flex-col">
          {friends.map((friend) => {
            const on = chosen.has(friend.id);
            return (
              <li key={friend.id}>
                <button
                  type="button"
                  aria-pressed={on}
                  disabled={!on && chosen.size >= MOST_FRIENDS}
                  onClick={() => toggle(friend.id)}
                  className="flex min-h-12 w-full items-center justify-between gap-4 rounded-[12px] px-3 text-left text-[17px] text-ink transition-colors duration-200 hover:bg-mist disabled:cursor-not-allowed disabled:opacity-55"
                >
                  <span className="min-w-0 truncate">{friend.nick}</span>
                  <Icon name="check" size={20} className={cn('shrink-0 text-violet', !on && 'invisible')} />
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Sheet>
  );
}

/** Sentences about a day or a pair of charts, each marked as helping or not. */
function Reasons({ reasons, night }: { reasons: readonly { text: string; tone: 'helps' | 'harms' }[]; night?: boolean }) {
  return (
    <ul className="flex flex-col gap-2">
      {reasons.map((reason) => (
        <li key={reason.text} className={cn('flex items-baseline gap-3 leading-relaxed', night ? 'text-[16px] text-night-ink' : 'text-[15px] text-ink-2')}>
          <Mark kind={reason.tone === 'helps' ? 'flow' : 'test'} tone={night ? 'night' : 'light'} className="size-[9px]" />
          <span>{reason.text}</span>
        </li>
      ))}
    </ul>
  );
}

/** The month's best days left for the plan, the best first. Choosing one opens its reading. */
export function BestDays({ month, company, selected, onChoose, onNextMonth }: {
  month: PickedMonth;
  /** The friends the days are chosen with. */
  company: readonly PlanFriend[];
  selected: string | null;
  onChoose: (date: string) => void;
  /** Left out when the calendar goes no further. */
  onNextMonth?: () => void;
}) {
  const of = PLANS.find((p) => p.id === month.purpose)?.of ?? month.name.toLowerCase();
  // How each friend's chart meets the member's for this plan, whatever the day.
  const tied = (month.company ?? []).flatMap((entry) => {
    const friend = company.find((f) => f.id === entry.id);
    return friend && entry.ties.length ? [{ friend, ties: entry.ties }] : [];
  });
  const days = month.best.map((date) => month.days.find((d) => d.date === date)).filter((d): d is PickedDay => d !== undefined);
  const count = (grade: DayGrade) => month.days.filter((d) => d.grade === grade).length;

  return (
    <Panel className="flex flex-col gap-3 md:p-8">
      <div className="flex flex-col gap-1">
        <h3 className="font-display text-[26px] leading-tight text-ink">Best days for {of}</h3>
        <p className="text-[15px] text-ink-2">{count('good')} good, {count('fair')} fair, {count('avoid')} to skip this month.</p>
      </div>
      {tied.map(({ friend, ties }) => (
        <div key={friend.id} className="flex flex-col gap-2">
          <h4 className="text-[16px] font-semibold text-ink">You and {friend.nick}</h4>
          <Reasons reasons={ties} />
        </div>
      ))}
      {days.length === 0 ? (
        <div className="flex flex-col items-start gap-3">
          <p className="text-[17px] text-ink">No day left this month suits it.</p>
          {onNextMonth && <Button variant="quiet" size="sm" onClick={onNextMonth}>See next month</Button>}
        </div>
      ) : (
        <ul className="-mx-2 flex flex-col">
          {days.map((day) => {
            const hours = day.hours?.[0];
            const helps = day.reasons?.find((reason) => reason.tone === 'helps');
            return (
              <li key={day.date}>
                <button
                  type="button"
                  onClick={() => onChoose(day.date)}
                  aria-pressed={selected === day.date}
                  aria-label={`Best day ${day.rank ?? ''}: ${longDate(day.date)}, ${day.label}`}
                  className={cn(
                    'flex w-full items-start gap-3 rounded-[14px] px-2 py-2.5 text-left transition-colors duration-200',
                    selected === day.date ? 'bg-violet-soft' : 'hover:bg-mist',
                  )}
                >
                  <RankBadge rank={day.rank ?? 0} large />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="flex flex-wrap items-baseline gap-x-2.5">
                      <span className="text-[17px] font-semibold text-ink">{nearDate(day.date)}</span>
                      <span className={cn('text-[14px] font-semibold', day.grade === 'good' ? 'text-gold-ink' : 'text-ink-muted')}>{day.grade === 'good' ? 'Good' : 'Fair'}</span>
                    </span>
                    {hours && <span className="text-[15px] text-ink-2">{hoursText(hours.from, hours.until)} · {hours.note}</span>}
                    {helps && <span className="text-[14px] leading-relaxed text-ink-muted">{helps.text}</span>}
                  </span>
                  <Icon name="chevronRight" size={18} className="mt-1 shrink-0 text-ink-muted" />
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Panel>
  );
}

/** One person's word for the day: "You good", "Ben fair". */
function Who({ name, grade }: { name: string; grade: DayGrade }) {
  return (
    <li className="flex items-baseline gap-2.5 text-[16px]">
      <Mark kind={GRADE[grade].mark} tone="night" className="size-[9px]" />
      <span className="font-semibold text-night-ink">{name}</span>
      <span className="text-night-ink-2">{GRADE[grade].word}</span>
    </li>
  );
}

/**
 * A day read for the plan, on a night panel: what it is, for whom, why, its
 * best hours, and a way to put it in the member's own calendar.
 */
export function PlanDayReading({ month, day, company }: { month: PickedMonth; day: PickedDay; company: readonly PlanFriend[] }) {
  const names = useMemo(() => new Map(company.map((f) => [f.id, f.nick])), [company]);
  const reasons = day.reasons ?? [];
  const hours = day.hours ?? [];
  const byPlanet = hours.some((h) => h.note.startsWith('The hour'));

  return (
    <NightPanel className="md:p-9">
      <div className="flex flex-col gap-5">
        <div className="flex flex-col gap-1.5">
          <p className="text-[15px] font-semibold text-night-muted">{month.name} · {longDate(day.date)}</p>
          <h3
            className={cn(
              'font-display text-[30px] leading-[1.1] [text-wrap:balance] md:text-[36px]',
              day.grade === 'good' ? 'text-gold-bright' : day.grade === 'avoid' ? 'text-rose-bright' : 'text-night-ink',
            )}
          >
            {day.label}
          </h3>
        </div>
        {day.you && (
          <ul className="flex flex-col gap-1.5">
            <Who name="You" grade={day.you} />
            {(day.friends ?? []).map((friend) => <Who key={friend.id} name={names.get(friend.id) ?? 'A friend'} grade={friend.grade} />)}
            {(day.together ?? []).map((tie) => (
              <li key={`${tie.planet} ${tie.tone}`} className="pt-1 text-[15px] leading-relaxed text-night-ink-2">{togetherText(tie, names)}</li>
            ))}
          </ul>
        )}
        {reasons.length > 0 && (
          <div className="flex flex-col gap-2.5">
            <h4 className="font-display text-[22px] leading-tight text-night-ink">Why</h4>
            <Reasons reasons={reasons} night />
          </div>
        )}
        {(day.friends ?? []).map((friend) => friend.reasons?.length ? (
          <div key={friend.id} className="flex flex-col gap-2.5">
            <h4 className="font-display text-[22px] leading-tight text-night-ink">With {names.get(friend.id) ?? 'a friend'}</h4>
            <Reasons reasons={friend.reasons} night />
          </div>
        ) : null)}
        {hours.length > 0 && (
          <div className="flex flex-col gap-2.5">
            <h4 className="font-display text-[22px] leading-tight text-night-ink">Best hours</h4>
            <ul className="flex flex-col gap-1.5">
              {hours.map((h) => (
                <li key={`${h.from} ${h.note}`} className="flex flex-wrap items-baseline gap-x-3 text-[16px]">
                  <span className="font-semibold tabular-nums text-night-ink">{hoursText(h.from, h.until)}</span>
                  <span className="text-night-ink-2">{h.note}</span>
                </li>
              ))}
            </ul>
            {month.hoursAt && byPlanet && (
              <p className="text-[14px] leading-relaxed text-night-muted">The hours of the planets are counted from sunrise {month.hoursAt}.</p>
            )}
          </div>
        )}
        {day.idle && (
          <p className="text-[14px] leading-relaxed text-night-muted">
            From {hoursText(day.idle.from, day.idle.until)} the Moon makes no contact. Better to begin nothing then.
          </p>
        )}
        {!day.past && day.grade !== 'avoid' && (
          <Button variant="night" size="sm" onClick={() => saveEvent(month, day)} className="self-start hover:bg-[#a3e6b6] active:bg-[#6fcf8c]">
            Add to calendar
          </Button>
        )}
      </div>
    </NightPanel>
  );
}
