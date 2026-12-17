//! The day for a plan: which days of a month suit something a member means
//! to do, read from the sky of each day and from their own chart.
//!
//! The rules are the ones the old books give for choosing a day (William
//! Lilly, *Christian Astrology*, 1647; Nicholas Culpeper's elections in
//! *Opus Astrologicum*, 1654; the considerations of Guido Bonatus in *Anima
//! Astrologiae*, 1676; Vivian Robson, *Electional Astrology*, 1937). A day is
//! read three ways, and it shows something of each that speaks.
//!
//! The Moon: growing for what should grow, not too close to the Sun, not
//! without a contact left in its sign, coming to Venus or Jupiter and not to
//! Mars or Saturn. Where a book makes an exception it is kept: an idle Moon
//! matters less in four signs and not at all for a feast, a journey does not
//! start under a fixed sign, and a marriage wants the Moon clear of Mars and
//! Saturn at any angle.
//!
//! The planets of the sky among themselves: the ones that stand for the
//! matter should not be retrograde, and each plan has its own list of the
//! angles between two planets that help it or harm it. Venus with Mars
//! speaks of a date and says nothing of a contract. Mercury with Saturn does
//! the reverse.
//!
//! The person's own chart, with which the day has to agree: what every
//! planet of the sky does that day to the points of the chart the matter
//! touches. Those are its planets and the planets that rule its houses in
//! that chart, so two people get different days for the same plan. They are
//! read as Lilly reads a planet passing over a chart (*Christian Astrology*,
//! page 741). The lights, Venus, Jupiter and the two angles of the chart
//! speak of any day, whatever it is for. Venus or Jupiter at the start of
//! the house of the matter, or at an easy angle to it, make the day apt for
//! it, and Mars or Saturn there the reverse. Mars passes in two or three
//! days. And as Ptolemy has it (*Tetrabiblos*, IV 10), a planet does to a
//! point what it stood to it at birth: one that stood well to it helps more,
//! one that stood against it harms more and helps less. The Moon's passing
//! speaks of the day and a slow planet's of the season, so the slower a
//! planet the less it says of one day. Uranus is read as Alan Leo reads it
//! (*The Progressed Horoscope*, 1906), and Neptune and Pluto, which the old
//! books could not know, as the later ones read them (Robert Hand, *Planets
//! in Transit*, 1976).
//!
//! The hours are the planetary hours the Key of Solomon gives each matter,
//! and the hours in which the Moon comes to a point of the chart.
//!
//! A rule counts by how firmly those books hold it, times how closely the day
//! meets it. The order is Lilly's table of strengths: Venus or Jupiter help
//! as much as Mars or Saturn harm, two planets together count five where a
//! trine or a hard angle counts four and a sextile three, the matter's
//! planet is weak while it goes backward or is hidden by the Sun, and a
//! contact still to come counts more than one that is past. How much the
//! Moon weighs beside the planets, and where a good day begins, no book
//! gives: those are set here. Only what was found leaves the server: a word
//! for the day, the sentences that say why, and its hours. Never a number.
//!
//! A day chosen with friends is the day of the one it suits least, each read
//! from their own chart. A friend is someone who has agreed with the member
//! to compare charts, and of their chart the member sees what that agreement
//! covers: the word for the day, what the sky does to it, and how it meets
//! the member's own. Each plan has its list of the contacts between two
//! charts that speak of doing it together, the same contacts a comparison
//! shows, the Sun and the Moon first as Ptolemy has it (*Tetrabiblos*, IV 5
//! and 7). Among days of the same word, the one on which a planet stands on
//! such a contact, or reaches both charts at once, comes first: Ptolemy has
//! friends fall silent while Mars or Saturn pass over what joins their
//! charts, and make up when Venus or Jupiter do.
//!
//! The sky is the grid of noons the scorer keeps anyway, read once for a
//! request however many charts a day is chosen for.
use super::{
    ANGLES, DAY_MS, HOUR_MS, JUPITER, MARS, MERCURY, MOON, NEEDS_HOUR, PLUTO, POINTS, Path, SATURN,
    SUN, Stand, VENUS, crossing, iso,
};
use crate::{
    display::calendar::bounds,
    ephemeris::{self as eph, norm, wrap},
    flight,
    platform::{
        Error, Platform, Result, User, compare, refused, wellbeing::hermetic::planet_hours,
    },
    security::strict,
    transits,
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;

pub(super) fn router() -> Router<Platform> {
    Router::new().route("/api/astrology/pick-a-day", post(pick))
}

/// How many months past the one it is a month may be asked about.
const MONTHS_AHEAD: i32 = 12;
/// How many friends a day may be chosen with.
const FRIENDS: usize = 5;
/// How often one member may ask in a minute.
const PER_MINUTE: u32 = 30;
/// The waking day, from eight in the morning to ten at night.
const WAKE: (i64, i64) = (8 * HOUR_MS, 22 * HOUR_MS);
/// From when in the morning a contact of the Moon counts for the day.
const MOON_FROM: i64 = 6 * HOUR_MS;
/// How far apart the sky is looked at for the Moon's contacts.
const STEP_MS: i64 = 2 * HOUR_MS;
/// How much of the sky is read before the first day and after the last.
const MARGIN_MS: i64 = 4 * DAY_MS;
/// How many reasons a day shows, and how many of one kind before the other
/// kinds have had their say.
const REASONS: usize = 6;
const OF_A_KIND: usize = 2;
/// How many reasons a day shows of a friend, and how many contacts between
/// the two charts a plan names.
const OF_A_FRIEND: usize = 3;
const BONDS: usize = 3;
/// How many of a month's days are named as its best.
const BEST: usize = 3;

// Planets past Saturn, in `eph::PLANETS`' order.
const URANUS: usize = 7;
const NEPTUNE: usize = 8;
// Points past the planets, in `POINTS`' order.
const ASCENDANT: usize = 7;
const MIDHEAVEN: usize = 8;
/// The planet that rules each sign, from Aries on, as the old books have it.
const LORDS: [usize; 12] = [
    MARS, VENUS, MERCURY, MOON, SUN, MERCURY, VENUS, MARS, JUPITER, SATURN, SATURN, JUPITER,
];

// How firmly each rule is held. The Moon's rules come to about half of what
// a day weighs, and the planets among themselves and on the chart to the
// other half: the Moon says something of every day and to everyone alike,
// and a day is chosen for one person and one matter.
/// The Moon without a contact left in its sign, for a whole waking day.
const IDLE: f64 = 2.4;
/// The Moon hidden by the Sun: from fifteen degrees before it meets the
/// Sun to twelve degrees after.
const DARK: f64 = 2.;
const HIDES: (f64, f64) = (15., 12.);
/// The Moon growing, and waning. The books count one as much for a
/// beginning as the other against it.
const GROWING: f64 = 0.8;
const WANING: f64 = 0.8;
/// The Moon coming to Venus or Jupiter.
const KIND: f64 = 1.3;
/// The Moon coming to Mars or Saturn.
const HARSH: f64 = 1.3;
/// The same at an easy angle, which only the rules for a marriage hold
/// against a day.
const EVEN_SO: f64 = 0.6;
/// How much of an idle Moon is left in Taurus, Cancer, Sagittarius and
/// Pisces, in signs' order, where the books fear it less.
const EASED: f64 = 0.5;
const EASES: [usize; 4] = [1, 3, 8, 11];
/// The Moon at an easy angle to the Sun.
const SUNLIT: f64 = 0.7;
/// The Moon coming to Mercury, where words are the matter.
const WORDS: f64 = 1.;
/// Together the Moon's contacts of a day count no more than this either way.
const MOON_MOST: f64 = 2.;
/// The Moon from 15 Libra to 15 Scorpio.
const BURNT: f64 = 0.7;
/// The matter's planet retrograde, where the books forbid it, and where they
/// only warn.
const BACKWARD: (f64, f64) = (2., 1.);
/// The matter's planet hidden by the Sun, within this many degrees of it.
/// It counts as a warning does, half that at the edge, and less of a planet
/// that stays hidden for weeks, as a contact that lingers does.
const HIDDEN: f64 = 8.5;
/// Two planets of the sky at an angle the plan reads: with Venus or Jupiter
/// in it when it helps, with Mars or Saturn in it when it harms, as much one
/// way as the other, and less with neither or with a planet the old books
/// could not know. A hard angle with Venus or Jupiter and neither Mars nor
/// Saturn in it counts least: the old books hold nothing against it.
const HELPED: f64 = 3.;
const PRESSED: f64 = 3.;
const STIRRED: f64 = 1.8;
const OVERDONE: f64 = 0.7;
/// How much an angle counts beside the others: two planets together, a
/// sextile, and the rest. Five, three and four in Lilly's table.
const TOGETHER_COUNTS: f64 = 1.25;
const SEXTILE_COUNTS: f64 = 0.75;
/// How much is left of a contact that is past.
const PAST: f64 = 0.5;
/// How far apart two planets of the sky still count as together.
const STAR_ORB: f64 = 3.;
/// The planet that rules the plan's first house in a chart, as a point of
/// it, and the one that rules its second.
const RULES: [f64; 2] = [0.8, 0.6];
/// A planet of the sky on a contact between two charts moves the day this
/// far among the days of its word.
const BOND: f64 = 1.;
/// The Moon in a sign of the kind the matter wants.
const STEADY: f64 = 0.7;
/// The Moon in the house of the matter.
const HOUSE: f64 = 1.;
/// How much a planet of the sky on a point of the chart counts beside the
/// rest of the day.
const TOUCHES: f64 = 1.9;
/// How close a planet has to be to a point of the chart: three degrees for
/// the Sun, Mercury and Venus, and half that for Mars, which Lilly has act
/// for two or three days, and for those that stay for weeks.
const TOUCH_ORB: (f64, f64) = (3., 1.5);
/// The points of a chart Lilly reads for any day, whatever it is for: the
/// lights, Venus, Jupiter and the two angles. A plan that is not about one
/// of them reads it this much.
const ANY_DAY: [usize; 6] = [SUN, MOON, VENUS, JUPITER, ASCENDANT, MIDHEAVEN];
const ANYWAY: f64 = 0.35;
/// A planet that stood at an easy angle to a point at birth helps it this
/// much more when it comes to it again, and one that stood at a hard angle
/// harms it this much more.
const KIN: f64 = 1.25;
/// What is left of the help of a planet that stood at a hard angle to the
/// point at birth.
const ESTRANGED: f64 = 0.5;
/// A contact of the Moon lasts hours where another planet's lasts days.
const MOON_SHARE: f64 = 0.5;
/// A planet that stays on a point for weeks says less about one of its days
/// than one that passes in a few: down to this share, for one that moves less
/// than half a degree a day.
const SLOW_SHARE: f64 = 0.5;
/// What counts less than this is not worth a sentence.
const WORTH: f64 = 0.3;
/// A planet that reaches the member's chart and a friend's on the same day
/// moves the day this far up or down among the days of its word, and two of
/// them twice as far.
const TOGETHER: f64 = 0.75;
/// How many of them a day shows.
const TOGETHERS: usize = 3;
/// From here a day is good, and from here down it is not the day.
const GOOD: f64 = 2.6;
const AVOID: f64 = -2.6;

/// What a day is chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Purpose {
    Date,
    Talk,
    Ask,
    Trip,
    Start,
    Sign,
    Party,
    Wedding,
    Rest,
}
/// What the Moon should be doing for a plan.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wants {
    /// Something that should grow: a growing Moon, and never an idle one.
    Growth,
    /// Something to enjoy: a growing Moon, and an idle one does no harm.
    Pleasure,
    /// Something that only needs a clear head.
    Clarity,
    /// Nothing at all.
    Quiet,
}
/// How long what is begun should hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    Quick,
    Lasting,
}
/// How two planets standing together are read: as an easy angle, as a hard
/// one, or not at all where the books do not agree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joined {
    Easy,
    Hard,
    Unread,
}
use Joined::{Easy, Hard, Unread};
/// Two planets whose angle speaks of a plan, in the sky or one in each of two
/// charts, and what it brings when the angle is easy and when it is hard.
/// Where one of the two is empty the books say nothing of it.
struct Pair {
    of: (usize, usize),
    joined: Joined,
    easy: &'static str,
    hard: &'static str,
}
const fn pair(a: usize, b: usize, joined: Joined, easy: &'static str, hard: &'static str) -> Pair {
    Pair {
        of: (a, b),
        joined,
        easy,
        hard,
    }
}
impl Pair {
    /// Whether the angle helps the plan, and what it brings. `None` where it
    /// says nothing.
    fn brings(&self, stand: Stand) -> Option<(bool, &'static str)> {
        let helps = match (stand, self.joined) {
            (Stand::Flows, _) | (Stand::Meets, Easy) => true,
            (Stand::Tests, _) | (Stand::Meets, Hard) => false,
            (Stand::Meets, Unread) => return None,
        };
        let text = if helps { self.easy } else { self.hard };
        (!text.is_empty()).then_some((helps, text))
    }
}

// What two planets of the sky bring each plan.
#[rustfmt::skip]
const DATE_SKY: &[Pair] = &[
    pair(VENUS, MARS, Easy, "Attraction comes easily.", "Attraction runs hot, and tempers with it."),
    pair(VENUS, JUPITER, Easy, "Warmth and generosity come easily.", "It is easy to promise too much."),
    pair(VENUS, SATURN, Hard, "Feelings are steady and meant.", "Feelings are held back."),
    pair(VENUS, URANUS, Easy, "Something new and exciting is in the air.", "Hearts change quickly."),
    pair(VENUS, NEPTUNE, Easy, "Romance is in the air.", "It is easy to see what is not there."),
    pair(VENUS, PLUTO, Unread, "Feelings run deep.", "Jealousy comes up easily."),
    pair(MERCURY, VENUS, Easy, "Sweet words come easily.", ""),
];
#[rustfmt::skip]
const TALK_SKY: &[Pair] = &[
    pair(MERCURY, JUPITER, Easy, "You see the whole picture and mean well.", "It is easy to say too much."),
    pair(MERCURY, SATURN, Unread, "Words are sober and to the point.", "Words come out cold or stay unsaid."),
    pair(MERCURY, MARS, Hard, "You can say it straight.", "Words turn sharp."),
    pair(MERCURY, VENUS, Easy, "Kind words come easily.", ""),
    pair(MERCURY, URANUS, Unread, "A fresh view opens.", "Words jump ahead of thought."),
    pair(MERCURY, NEPTUNE, Hard, "You sense what the other means.", "It is easy to be misunderstood."),
    pair(MERCURY, PLUTO, Unread, "You get to the bottom of it.", "The talk turns into a test of wills."),
    pair(SUN, MARS, Hard, "", "Pride and temper are close to the surface."),
];
#[rustfmt::skip]
const ASK_SKY: &[Pair] = &[
    pair(SUN, JUPITER, Easy, "Generosity is in the air.", "It is easy to ask for too much."),
    pair(SUN, SATURN, Hard, "Those in charge are steady and fair.", "Those in charge say no more easily."),
    pair(SUN, MARS, Unread, "You have the nerve to ask.", "Pride and temper clash."),
    pair(MERCURY, JUPITER, Easy, "Your case is heard with good will.", "It is easy to overstate your case."),
    pair(MERCURY, SATURN, Unread, "A careful, exact case is heard.", "Answers come slowly, and often as a no."),
    pair(VENUS, JUPITER, Easy, "Favours are given gladly.", ""),
    pair(MARS, JUPITER, Easy, "Boldness pays.", "It is easy to push too far."),
    pair(SUN, URANUS, Unread, "A new chance opens.", "The answer is not the one you expect."),
    pair(SUN, NEPTUNE, Hard, "", "What is promised stays vague."),
    pair(SUN, PLUTO, Hard, "You carry weight.", "It turns into a test of power."),
];
#[rustfmt::skip]
const TRIP_SKY: &[Pair] = &[
    pair(MERCURY, JUPITER, Easy, "Travel plans come together.", "Plans are bigger than the time you have."),
    pair(MERCURY, SATURN, Hard, "Timetables hold.", "Delays are likely."),
    pair(MERCURY, MARS, Hard, "You get going quickly.", "Haste makes mistakes on the road."),
    pair(MERCURY, URANUS, Hard, "A change of plan turns out well.", "Plans change at the last minute."),
    pair(MERCURY, NEPTUNE, Hard, "", "Details get lost. Check times and tickets twice."),
    pair(MARS, URANUS, Hard, "", "Take extra care on the road."),
    pair(MARS, SATURN, Hard, "", "Things break down or get stuck."),
    pair(SUN, JUPITER, Easy, "The road is open.", ""),
    pair(VENUS, JUPITER, Easy, "The trip is a pleasure.", ""),
];
#[rustfmt::skip]
const START_SKY: &[Pair] = &[
    pair(SUN, JUPITER, Easy, "What begins now has luck behind it.", "It is easy to start too big."),
    pair(SUN, MARS, Unread, "You have the drive to begin.", "You push too hard too soon."),
    pair(SUN, SATURN, Hard, "What begins now is built to last.", "It starts under a weight."),
    pair(MARS, JUPITER, Easy, "Bold moves pay off.", "It is easy to overreach."),
    pair(MARS, SATURN, Hard, "Effort is steady and lasts.", "You push against a wall."),
    pair(SUN, URANUS, Unread, "A fresh way opens.", "Things turn over without warning."),
    pair(SUN, NEPTUNE, Hard, "", "The aim is not clear yet."),
    pair(SUN, PLUTO, Unread, "You can begin again from the ground up.", "Others push back hard."),
    pair(MERCURY, JUPITER, Easy, "The plan is sound and well received.", ""),
];
#[rustfmt::skip]
const SIGN_SKY: &[Pair] = &[
    pair(MERCURY, SATURN, Unread, "Terms are clear and hold.", "Terms are hard, or the paper is late."),
    pair(MERCURY, JUPITER, Easy, "The deal is made in good faith.", "The promise is bigger than the paper."),
    pair(MERCURY, MARS, Hard, "It gets done without fuss.", "The terms are argued over."),
    pair(MERCURY, NEPTUNE, Hard, "", "The small print hides something. Read it twice."),
    pair(MERCURY, URANUS, Hard, "", "Terms change at the last minute."),
    pair(MERCURY, PLUTO, Unread, "You see what is behind the terms.", "One side presses the other."),
    pair(MERCURY, VENUS, Easy, "Both sides agree gladly.", ""),
    pair(SUN, SATURN, Hard, "Commitments made now hold.", "The commitment weighs on you."),
];
#[rustfmt::skip]
const PARTY_SKY: &[Pair] = &[
    pair(VENUS, JUPITER, Easy, "Joy and generosity fill the room.", "It is easy to overdo it."),
    pair(VENUS, MARS, Easy, "There is a spark in the room.", "Flirting turns into friction."),
    pair(VENUS, SATURN, Hard, "Old friends feel close.", "The mood stays cool."),
    pair(VENUS, URANUS, Easy, "Surprises are fun.", "The mood swings without warning."),
    pair(VENUS, NEPTUNE, Easy, "Music and mood carry everyone.", "It is easy to drink too much."),
    pair(SUN, JUPITER, Easy, "Spirits are high.", "It is easy to overdo it."),
    pair(MARS, JUPITER, Unread, "Energy is high.", "Things get loud and rough."),
    pair(MERCURY, VENUS, Easy, "Talk is light and friendly.", ""),
    pair(MARS, SATURN, Hard, "", "The mood is tense."),
];
#[rustfmt::skip]
const WEDDING_SKY: &[Pair] = &[
    pair(VENUS, JUPITER, Easy, "Love has luck behind it.", ""),
    pair(VENUS, SATURN, Hard, "The promise holds.", "Love is weighed down by duty."),
    pair(VENUS, MARS, Unread, "Love and desire agree.", "Love comes with quarrels."),
    pair(VENUS, URANUS, Hard, "", "Hearts want freedom more than a promise."),
    pair(VENUS, NEPTUNE, Unread, "The day is tender and moving.", "Hopes run ahead of what is real."),
    pair(VENUS, PLUTO, Unread, "The bond goes deep.", "Jealousy and control come up."),
    pair(SUN, JUPITER, Easy, "The day has good will behind it.", ""),
    pair(SUN, SATURN, Hard, "Promises made now last.", "The day feels like a duty."),
    pair(MARS, SATURN, Hard, "", "The day begins under strain."),
];
#[rustfmt::skip]
const REST_SKY: &[Pair] = &[
    pair(VENUS, NEPTUNE, Easy, "Ease comes without effort.", ""),
    pair(VENUS, JUPITER, Easy, "It is easy to be good to yourself.", ""),
    pair(SUN, NEPTUNE, Easy, "It is easy to let go.", ""),
    pair(SUN, SATURN, Unread, "A slow, steady day.", "Duty calls you back."),
    pair(SUN, MARS, Hard, "", "You feel pushed to act."),
    pair(MERCURY, MARS, Hard, "", "The mind will not slow down."),
    pair(MERCURY, URANUS, Hard, "", "News and messages keep coming."),
    pair(MARS, URANUS, Hard, "", "The air is restless."),
];

// What a planet in one chart at an angle to a planet in another says of
// doing a thing together, the contacts the books hold most telling first.
#[rustfmt::skip]
const LOVE: &[Pair] = &[
    pair(VENUS, MARS, Easy, "You want each other in ways that fit.", "The pull is strong and comes with friction."),
    pair(SUN, MOON, Easy, "You feel at home with each other.", "What one wants and what the other feels differ."),
    pair(SUN, VENUS, Easy, "One of you delights the other.", "One of you tries too hard to please."),
    pair(MOON, VENUS, Easy, "You are tender with each other.", "Comfort offered is not always the comfort needed."),
    pair(VENUS, VENUS, Easy, "You like the same things.", "You show liking in different ways."),
    pair(MOON, MOON, Easy, "Your moods agree.", "Your moods clash."),
    pair(VENUS, JUPITER, Easy, "You are generous with each other.", ""),
    pair(VENUS, SATURN, Unread, "Feelings are steady and meant.", "One of you holds back."),
    pair(MOON, MARS, Hard, "", "Tempers rise fast between you."),
];
#[rustfmt::skip]
const VOWS: &[Pair] = &[
    pair(SUN, MOON, Easy, "You feel at home with each other.", "What one wants and what the other feels differ."),
    pair(MOON, MOON, Easy, "Your moods agree.", "Your moods clash."),
    pair(SUN, SUN, Easy, "You want the same from life.", "Both of you want to lead."),
    pair(VENUS, MARS, Easy, "You want each other in ways that fit.", "The pull is strong and comes with friction."),
    pair(MOON, VENUS, Easy, "You are tender with each other.", "Comfort offered is not always the comfort needed."),
    pair(VENUS, SATURN, Unread, "Love that is meant and lasts.", "One of you holds back."),
    pair(SUN, SATURN, Unread, "You can count on each other.", "One of you feels held down."),
    pair(MOON, SATURN, Unread, "You can depend on each other.", "One feels judged and the other burdened."),
    pair(VENUS, VENUS, Easy, "You love in the same way.", "You show love in different ways."),
];
#[rustfmt::skip]
const WORDS_BETWEEN: &[Pair] = &[
    pair(MERCURY, MERCURY, Easy, "You understand each other quickly.", "You think differently, so say it twice."),
    pair(SUN, MERCURY, Easy, "One of you finds the words for the other.", "You often have to explain yourselves."),
    pair(MOON, MERCURY, Easy, "Feelings can be put into words.", "What is said and what is felt miss each other."),
    pair(MERCURY, MARS, Hard, "You can be direct with each other.", "Words turn sharp between you."),
    pair(MERCURY, SATURN, Hard, "You take each other seriously.", "One of you feels judged."),
    pair(MERCURY, JUPITER, Easy, "You hear each other with good will.", "You talk past each other with big words."),
    pair(MOON, MARS, Hard, "You stand up for each other.", "Tempers rise fast between you."),
    pair(MARS, MARS, Unread, "You pull the same way.", "You argue easily."),
    pair(SUN, SATURN, Unread, "You can count on each other.", "One of you feels held down."),
];
#[rustfmt::skip]
const COMPANY: &[Pair] = &[
    pair(MOON, MOON, Easy, "You need the same things.", "You tire at different times."),
    pair(SUN, SUN, Easy, "You want the same from it.", "Both of you want to lead."),
    pair(SUN, MOON, Easy, "You feel at home with each other.", "What one wants and what the other feels differ."),
    pair(SUN, JUPITER, Easy, "One of you brings the other luck.", "You talk each other into too much."),
    pair(MOON, JUPITER, Easy, "You lift the mood for each other.", ""),
    pair(VENUS, JUPITER, Easy, "You enjoy things together.", ""),
    pair(VENUS, VENUS, Easy, "You like the same things.", "You like different things."),
    pair(MARS, MARS, Unread, "You move at the same pace.", "You pull different ways."),
    pair(MARS, SATURN, Hard, "", "One pushes while the other slows down."),
    pair(MERCURY, MERCURY, Easy, "You plan easily together.", "You plan in different ways."),
];

/// What each planet of the sky brings a plan when it helps a point of a
/// chart, and when it harms one: the Sun, then Mercury to Saturn. Said of no
/// one, so that it reads the same of the member's chart and of a friend's.
type Brings = [(&'static str, &'static str); 6];
#[rustfmt::skip]
const DATE_BRINGS: Brings = [
    ("Charm shows without effort.", "Pride gets in the way."),
    ("Talk flows easily.", "Words come out wrong."),
    ("Affection comes easily.", "It is easy to try too hard to please."),
    ("Desire is awake.", "Tempers are short."),
    ("Luck in love is close.", "It is easy to promise too much."),
    ("Feelings are steady and meant.", "Shyness or distance holds things back."),
];
#[rustfmt::skip]
const TALK_BRINGS: Brings = [
    ("It is easy to stand by what is said.", "Pride makes it hard to give way."),
    ("The right words are there.", "Words come out wrong."),
    ("Things can be said kindly.", "Peace is kept at the cost of the point."),
    ("There is courage to say it.", "Anger speaks first."),
    ("Good will carries the talk.", "Too much gets said."),
    ("The talk stays calm and to the point.", "It feels heavy, and words are few."),
];
#[rustfmt::skip]
const ASK_BRINGS: Brings = [
    ("It is a day to be seen and heard.", "Pride gets in the way of asking."),
    ("The case is made clearly.", "The case comes out muddled."),
    ("Good will is easy to win.", "Charm is leaned on too much."),
    ("There is nerve to ask.", "Pushing too hard backfires."),
    ("A yes is more likely.", "It is easy to ask for too much."),
    ("A serious request is taken seriously.", "The answer is slow, or a no."),
];
#[rustfmt::skip]
const TRIP_BRINGS: Brings = [
    ("The way is clear.", "Too much is expected of the day."),
    ("Tickets, times and directions go smoothly.", "Mistakes with times and directions are likely."),
    ("The journey is pleasant.", "Comfort slows the start."),
    ("There is energy to get going.", "Haste and short tempers on the road."),
    ("The journey opens up.", "Too much is packed into the trip."),
    ("Everything runs to plan.", "Delays and waiting are likely."),
];
#[rustfmt::skip]
const START_BRINGS: Brings = [
    ("Confidence is high.", "Ego gets ahead of the work."),
    ("The plan is clear.", "The plan has holes."),
    ("Others warm to it.", "The easy way tempts."),
    ("There is drive to begin.", "It starts with a fight."),
    ("Luck backs a beginning.", "It is easy to start too big."),
    ("What begins now is built to last.", "It starts under a weight."),
];
#[rustfmt::skip]
const SIGN_BRINGS: Brings = [
    ("The terms can be stood by.", "Pride blocks a fair deal."),
    ("The details are clear.", "A detail gets missed."),
    ("Agreement comes gladly.", "Too much is given away to keep the peace."),
    ("It gets done without delay.", "The terms are fought over."),
    ("The deal is fair and generous.", "More is promised than can be kept."),
    ("The commitment holds.", "The terms are hard or the paper is late."),
];
#[rustfmt::skip]
const PARTY_BRINGS: Brings = [
    ("It is easy to shine.", "Everyone wants the spotlight."),
    ("Talk is lively.", "Gossip or a wrong word spoils the mood."),
    ("Warmth and good looks come easily.", "It is easy to overdo the pleasures."),
    ("Energy is high.", "A quarrel is close."),
    ("Joy is close.", "It is easy to overdo it."),
    ("Old friends feel close.", "The mood is flat."),
];
#[rustfmt::skip]
const WEDDING_BRINGS: Brings = [
    ("The day shines.", "Pride pulls against the promise."),
    ("The vows are said with ease.", "Arrangements go wrong."),
    ("Love shows easily.", "Looks matter more than the meaning."),
    ("Desire and courage are there.", "Nerves turn into quarrels."),
    ("The day has luck behind it.", "Too much is spent or promised."),
    ("The promise holds.", "The day feels like a duty."),
];
#[rustfmt::skip]
const REST_BRINGS: Brings = [
    ("The day is bright and easy.", "Something calls for attention."),
    ("The mind is at ease.", "The mind will not slow down."),
    ("Comfort comes easily.", "Comfort turns into too much."),
    ("There is strength to spare.", "Restlessness pulls."),
    ("Ease comes easily.", "It is easy to overdo."),
    ("Quiet feels solid.", "Duties weigh on the day."),
];
/// The same of Uranus, Neptune and Pluto, for a plan and for a day with
/// nothing in it.
#[rustfmt::skip]
const FAR_BRINGS: [(&str, &str); 3] = [
    ("Something new opens.", "Expect a surprise."),
    ("Feeling leads the way.", "Things are not what they seem."),
    ("It goes deep.", "It turns into a test of wills."),
];
#[rustfmt::skip]
const FAR_QUIET_BRINGS: [(&str, &str); 3] = [
    ("A change of air does good.", "Expect an interruption."),
    ("It is easy to drift and dream.", "Tired and sad are hard to tell apart."),
    ("Deep rest is possible.", "Old worries come up."),
];

/// A plan, and what in the sky and in a chart stands for it.
struct Plan {
    name: &'static str,
    /// As it reads after "A good day for".
    of: &'static str,
    about: &'static str,
    wants: Wants,
    pace: Option<Pace>,
    /// The planets of the sky that stand for the matter.
    stars: &'static [usize],
    /// The planets that hold the day back while retrograde, and whether the
    /// books forbid the day outright.
    backward: &'static [(usize, bool)],
    /// The points of the chart the matter touches, and how much each.
    points: &'static [(usize, f64)],
    /// The houses of the chart it belongs to, the first the most.
    houses: &'static [usize],
    /// The planets whose hours suit it, the best first.
    hours: &'static [usize],
    /// The angles between two planets of the sky that speak of it.
    sky: &'static [Pair],
    /// The contacts between two charts that speak of doing it together.
    bonds: &'static [Pair],
    /// What each planet of the sky brings it on a point of a chart.
    brings: &'static Brings,
    /// Whether the books keep the Moon from Mars and Saturn at any angle and
    /// from a hard one to the Sun, as they do for a marriage.
    guarded: bool,
}
/// The plans, in `Purpose`'s order.
static PLANS: [Plan; 9] = [
    Plan {
        name: "A date",
        of: "a date",
        about: "For a first date or an evening for two.",
        wants: Wants::Growth,
        pace: None,
        stars: &[VENUS],
        backward: &[(VENUS, true)],
        points: &[(VENUS, 1.), (MOON, 0.8), (MARS, 0.6), (ASCENDANT, 0.5)],
        houses: &[5, 7],
        hours: &[VENUS, MOON],
        sky: DATE_SKY,
        bonds: LOVE,
        brings: &DATE_BRINGS,
        guarded: false,
    },
    Plan {
        name: "A hard talk",
        of: "a hard talk",
        about: "For the talk you have been putting off.",
        wants: Wants::Clarity,
        pace: None,
        stars: &[MERCURY],
        backward: &[(MERCURY, false)],
        points: &[(MERCURY, 1.), (MOON, 0.8), (MARS, 0.6)],
        houses: &[3, 7],
        hours: &[MERCURY, MOON],
        sky: TALK_SKY,
        bonds: WORDS_BETWEEN,
        brings: &TALK_BRINGS,
        guarded: false,
    },
    Plan {
        name: "Asking for something",
        of: "asking for something",
        about: "For an interview, a raise or a favour.",
        wants: Wants::Growth,
        pace: None,
        stars: &[SUN, JUPITER],
        backward: &[(MERCURY, false)],
        points: &[(SUN, 1.), (MIDHEAVEN, 1.), (JUPITER, 0.7), (MERCURY, 0.5)],
        houses: &[10],
        hours: &[SUN, JUPITER],
        sky: ASK_SKY,
        bonds: WORDS_BETWEEN,
        brings: &ASK_BRINGS,
        guarded: false,
    },
    Plan {
        name: "A trip",
        of: "setting off",
        about: "For the day you set off.",
        wants: Wants::Growth,
        pace: Some(Pace::Quick),
        stars: &[MERCURY, JUPITER],
        backward: &[(MERCURY, false)],
        points: &[(MERCURY, 0.8), (JUPITER, 0.8), (MOON, 0.8)],
        houses: &[9, 3],
        hours: &[MOON, MERCURY],
        sky: TRIP_SKY,
        bonds: COMPANY,
        brings: &TRIP_BRINGS,
        guarded: false,
    },
    Plan {
        name: "A fresh start",
        of: "a fresh start",
        about: "For the first day of something new.",
        wants: Wants::Growth,
        pace: Some(Pace::Lasting),
        stars: &[SUN, JUPITER],
        backward: &[(MERCURY, false), (MARS, false)],
        points: &[(SUN, 1.), (ASCENDANT, 0.9), (JUPITER, 0.7), (MARS, 0.6)],
        houses: &[1, 10],
        hours: &[SUN, JUPITER],
        sky: START_SKY,
        bonds: COMPANY,
        brings: &START_BRINGS,
        guarded: false,
    },
    Plan {
        name: "Signing something",
        of: "signing something",
        about: "For a contract, a lease or any paper.",
        wants: Wants::Growth,
        pace: Some(Pace::Lasting),
        stars: &[MERCURY],
        backward: &[(MERCURY, true)],
        points: &[(MERCURY, 1.), (SATURN, 0.7), (JUPITER, 0.6)],
        houses: &[3, 7],
        hours: &[MERCURY, JUPITER],
        sky: SIGN_SKY,
        bonds: WORDS_BETWEEN,
        brings: &SIGN_BRINGS,
        guarded: false,
    },
    Plan {
        name: "A party",
        of: "a party",
        about: "For a party or a night with friends.",
        wants: Wants::Pleasure,
        pace: None,
        stars: &[VENUS, JUPITER],
        backward: &[(VENUS, false)],
        points: &[(VENUS, 1.), (JUPITER, 0.8), (MOON, 0.7), (SUN, 0.5)],
        houses: &[11, 5],
        hours: &[VENUS, JUPITER],
        sky: PARTY_SKY,
        bonds: COMPANY,
        brings: &PARTY_BRINGS,
        guarded: false,
    },
    Plan {
        name: "A wedding",
        of: "a wedding",
        about: "For the day you marry.",
        wants: Wants::Growth,
        pace: Some(Pace::Lasting),
        stars: &[VENUS, JUPITER],
        backward: &[(VENUS, true), (MERCURY, false)],
        points: &[(VENUS, 1.), (MOON, 0.9), (SUN, 0.6), (JUPITER, 0.6)],
        houses: &[7],
        hours: &[VENUS, JUPITER],
        sky: WEDDING_SKY,
        bonds: VOWS,
        brings: &WEDDING_BRINGS,
        guarded: true,
    },
    Plan {
        name: "A day off",
        of: "a day off",
        about: "For a day with nothing in it.",
        wants: Wants::Quiet,
        pace: None,
        stars: &[],
        backward: &[],
        points: &[(MOON, 1.), (SATURN, 0.5)],
        houses: &[12, 4],
        hours: &[],
        sky: REST_SKY,
        bonds: COMPANY,
        brings: &REST_BRINGS,
        guarded: false,
    },
];
impl Purpose {
    fn plan(self) -> &'static Plan {
        &PLANS[self as usize]
    }
}

/// What each house of a chart is the house of.
const HOUSES: [(&str, &str); 12] = [
    ("first", "the self"),
    ("second", "belongings"),
    ("third", "words and short trips"),
    ("fourth", "home"),
    ("fifth", "romance and play"),
    ("sixth", "daily work"),
    ("seventh", "the other person"),
    ("eighth", "what you share"),
    ("ninth", "long journeys"),
    ("tenth", "work and standing"),
    ("eleventh", "friends"),
    ("twelfth", "rest and retreat"),
];

/// A planet's name as a sentence takes it.
fn the(planet: usize, starts: bool) -> String {
    let name = eph::PLANETS[planet];
    match (planet <= MOON, starts) {
        (true, true) => format!("The {name}"),
        (true, false) => format!("the {name}"),
        _ => name.to_owned(),
    }
}
/// The part of the day a moment falls in, where the clock is `offset`
/// milliseconds ahead of UTC.
fn part(at: i64, offset: i64) -> &'static str {
    match (at + offset).rem_euclid(DAY_MS) / HOUR_MS {
        0..=11 => "in the morning",
        12..=16 => "in the afternoon",
        17..=21 => "in the evening",
        _ => "late at night",
    }
}

// ── The sky ─────────────────────────────────────────────────────────────────

/// A moment the Moon stands at an exact angle to another planet of the sky.
#[derive(Clone, Copy, Debug)]
struct Meeting {
    at: i64,
    planet: usize,
    stand: Stand,
    /// How much the angle counts beside the others.
    grade: f64,
}
/// How much an angle of so many degrees counts beside the others.
fn weighs(degrees: f64) -> f64 {
    match degrees as u16 {
        0 => TOGETHER_COUNTS,
        60 | 300 => SEXTILE_COUNTS,
        _ => 1.,
    }
}
/// How much is left of a contact `off` degrees from exact between two that
/// part by `speed` degrees a day: all of it while it is still to come or
/// exact that day, and less once it is past.
fn left(off: f64, speed: f64) -> f64 {
    if off * speed > 0. && off.abs() > speed.abs() / 2. {
        PAST
    } else {
        1.
    }
}
/// The sky over the days asked about. It is the same for everyone a day is
/// chosen with, and read once.
struct Sky<'a> {
    path: &'a Path,
    /// The Moon's contacts with the other planets, in the order they come.
    meetings: Vec<Meeting>,
    /// The stretches in which the Moon makes no further contact before it
    /// leaves its sign, and the sign, from Aries on.
    idle: Vec<(i64, i64, usize)>,
    /// Where the Moon is at each step from `from`.
    from: i64,
    moon: Vec<f64>,
}
/// The ten planets at a moment, or `None` outside the path.
fn all(path: &Path, at: i64) -> Option<[f64; 10]> {
    let mut sky = [0.; 10];
    for (planet, place) in sky.iter_mut().enumerate() {
        *place = path.longitude(planet, at)?;
    }
    Some(sky)
}
/// The moment between `from` and `to` at which `off` is zero.
fn moment(off: impl Fn(i64) -> f64, from: i64, to: i64) -> i64 {
    let span = (to - from) as f64;
    let part = crossing(|part| off(from + (span * part) as i64), 0., 1.);
    from + (span * part) as i64
}
impl<'a> Sky<'a> {
    /// Reads the sky from `from` to `to`.
    fn over(path: &'a Path, from: i64, to: i64) -> Option<Self> {
        let steps = (to - from).div_euclid(STEP_MS) + 1;
        let places: Vec<[f64; 10]> = (0..=steps)
            .map(|step| all(path, from + step * STEP_MS))
            .collect::<Option<_>>()?;
        let (mut meetings, mut ingresses) = (Vec::new(), Vec::new());
        for (step, pair) in (0_i64..).zip(places.windows(2)) {
            let (at, next) = (from + step * STEP_MS, from + (step + 1) * STEP_MS);
            let (a, b) = (&pair[0], &pair[1]);
            let sign = (b[MOON] / 30.).floor();
            if (a[MOON] / 30.).floor() != sign {
                let moon = |at| {
                    path.longitude(MOON, at)
                        .map_or(0., |m| wrap(m - sign * 30.))
                };
                ingresses.push((moment(moon, at, next), sign as usize % 12));
            }
            for planet in (0..10).filter(|planet| *planet != MOON) {
                for shape in &ANGLES {
                    let off = |moon: f64, other: f64| wrap(moon - other - shape.degrees);
                    let (before, after) = (off(a[MOON], a[planet]), off(b[MOON], b[planet]));
                    if before.abs() > 30. || after.abs() > 30. || (before < 0.) == (after < 0.) {
                        continue;
                    }
                    let apart = |at| match (path.longitude(MOON, at), path.longitude(planet, at)) {
                        (Some(moon), Some(other)) => off(moon, other),
                        _ => 0.,
                    };
                    meetings.push(Meeting {
                        at: moment(apart, at, next),
                        planet,
                        stand: shape.stand,
                        grade: weighs(shape.degrees),
                    });
                }
            }
        }
        meetings.sort_by_key(|meeting| meeting.at);
        let idle = ingresses
            .windows(2)
            .map(|pair| {
                let ((entered, sign), (leaves, _)) = (pair[0], pair[1]);
                let last = meetings
                    .iter()
                    .map(|meeting| meeting.at)
                    .filter(|at| (entered..leaves).contains(at))
                    .max();
                (last.unwrap_or(entered), leaves, sign)
            })
            .collect();
        Some(Self {
            path,
            meetings,
            idle,
            from,
            moon: places.iter().map(|sky| sky[MOON]).collect(),
        })
    }
    /// The day `date` of a member whose clock is `offset` milliseconds ahead.
    fn day(&self, date: NaiveDate, offset: i64) -> Option<DaySky> {
        let start = date.and_time(NaiveTime::MIN).and_utc().timestamp_millis() - offset;
        let noon = all(self.path, start + DAY_MS / 2)?;
        let later = all(self.path, start + DAY_MS / 2 + HOUR_MS)?;
        let mut speed = [0.; 10];
        for (planet, speed) in speed.iter_mut().enumerate() {
            *speed = wrap(later[planet] - noon[planet]) * 24.;
        }
        let (wake, sleep) = (start + WAKE.0, start + WAKE.1);
        let idle = self
            .idle
            .iter()
            .map(|(from, until, sign)| ((*from).max(wake), (*until).min(sleep), *sign))
            .find(|(from, until, _)| from < until);
        Some(DaySky {
            date,
            start,
            noon,
            speed,
            idle,
        })
    }
    /// The moments from `from` to `to` at which the Moon stands at an exact
    /// angle to a place of a chart, and how much each angle counts.
    fn touches(&self, natal: f64, from: i64, to: i64) -> Vec<(i64, Stand, f64)> {
        let mut found = Vec::new();
        let first = (from - self.from).div_euclid(STEP_MS).max(0);
        let steps = (first..).zip(self.moon.windows(2).skip(first as usize));
        for (step, pair) in steps {
            let (at, next) = (self.from + step * STEP_MS, self.from + (step + 1) * STEP_MS);
            if at >= to {
                break;
            }
            for shape in &ANGLES {
                let target = natal + shape.degrees;
                let (before, after) = (wrap(pair[0] - target), wrap(pair[1] - target));
                if before.abs() > 30. || after.abs() > 30. || (before < 0.) == (after < 0.) {
                    continue;
                }
                let moon = |at| {
                    self.path
                        .longitude(MOON, at)
                        .map_or(0., |m| wrap(m - target))
                };
                let exact = moment(moon, at, next);
                if (from..to).contains(&exact) {
                    found.push((exact, shape.stand, weighs(shape.degrees)));
                }
            }
        }
        found
    }
}
/// One day of the sky.
struct DaySky {
    date: NaiveDate,
    /// The member's midnight.
    start: i64,
    /// Where the planets are at the member's noon, and how many degrees a
    /// day each moves. Less than nothing is backward.
    noon: [f64; 10],
    speed: [f64; 10],
    /// The part of the waking day in which the Moon makes no contact, and the
    /// sign it is in.
    idle: Option<(i64, i64, usize)>,
}

/// What a thing found about a day is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The Moon: its light, its sign and what it comes to.
    Moon,
    /// The planets of the sky among themselves.
    Sky,
    /// A planet of the sky on a point of the chart.
    Chart,
    /// A planet of the sky on a contact between two charts.
    Between,
}
/// Something found about a day: how much it counts, for the plan or against
/// it, the sentence that says it, and the planet of the sky that does it to
/// the chart, where one does.
struct Found {
    kind: Kind,
    counts: f64,
    text: String,
    by: Option<usize>,
}
fn found(kind: Kind, counts: f64, text: impl Into<String>) -> Found {
    Found {
        kind,
        counts,
        text: text.into(),
        by: None,
    }
}
impl Found {
    fn by(mut self, planet: usize) -> Self {
        self.by = Some(planet);
        self
    }
}
/// The reasons a day shows out of everything found, the strongest first.
/// Each kind has its say before any has more than `of_a_kind`, and the Moon,
/// which says something of every day, takes more than that only where the
/// planets leave a day with fewer than half of what it may show.
fn shown(mut all: Vec<Found>, most: usize, of_a_kind: usize) -> Vec<Reason> {
    all.sort_by(|a, b| b.counts.abs().total_cmp(&a.counts.abs()));
    let mut taken = vec![false; all.len()];
    let mut left = most;
    for kind in [Kind::Between, Kind::Chart, Kind::Sky, Kind::Moon] {
        let of_it = (0..all.len()).filter(|i| all[*i].kind == kind);
        for i in of_it.take(of_a_kind.min(left)).collect::<Vec<_>>() {
            taken[i] = true;
            left -= 1;
        }
    }
    // What is left goes to the planets first.
    for i in 0..all.len() {
        if left > 0 && !taken[i] && all[i].kind != Kind::Moon {
            taken[i] = true;
            left -= 1;
        }
    }
    let few = most.div_ceil(2);
    let mut have = most - left;
    for flag in taken.iter_mut().filter(|flag| !**flag) {
        if have >= few {
            break;
        }
        *flag = true;
        have += 1;
    }
    all.into_iter()
        .zip(taken)
        .filter(|(_, taken)| *taken)
        .map(|(found, _)| Reason {
            tone: if found.counts < 0. {
                Tone::Harms
            } else {
                Tone::Helps
            },
            text: found.text,
        })
        .collect()
}

/// What the Moon coming to a planet of the sky counts for a plan, and what it
/// brings.
fn meets(plan: &Plan, planet: usize, stand: Stand) -> Option<(f64, &'static str)> {
    let easy = stand != Stand::Tests;
    let hard = stand != Stand::Flows;
    let counted = match planet {
        VENUS if easy => (KIND, "Warmth comes easily."),
        JUPITER if easy => (KIND, "Good will comes easily."),
        MARS if hard => (-HARSH, "Tempers are short."),
        SATURN if hard => (-HARSH, "Things feel heavy and slow."),
        MARS if plan.guarded => (
            -HARSH * EVEN_SO,
            "For a wedding the old books want the Moon clear of Mars.",
        ),
        SATURN if plan.guarded => (
            -HARSH * EVEN_SO,
            "For a wedding the old books want the Moon clear of Saturn.",
        ),
        SUN if stand == Stand::Flows => (SUNLIT, "Mood and will agree."),
        SUN if plan.guarded && stand == Stand::Tests => (-SUNLIT, "Wish and feeling pull apart."),
        MERCURY if plan.stars.contains(&MERCURY) && easy => (WORDS, "Words come easily."),
        MERCURY if plan.stars.contains(&MERCURY) => (-WORDS * 0.7, "Words catch."),
        _ => return None,
    };
    // The planet of the matter itself counts for more.
    let own = if plan.stars.contains(&planet) {
        1.25
    } else {
        1.
    };
    Some((counted.0 * own, counted.1))
}

/// How firmly the books hold an angle between two planets of the sky, for a
/// plan or against it: most with Mars or Saturn in it when it harms and with
/// Venus or Jupiter in it when it helps, less with a planet the old books
/// could not know, and least where Venus or Jupiter only overdo.
fn held_by(of: (usize, usize), helps: bool) -> f64 {
    let has = |planets: [usize; 2]| planets.contains(&of.0) || planets.contains(&of.1);
    let far = of.0 >= URANUS || of.1 >= URANUS;
    match helps {
        true if far => STIRRED,
        true if has([VENUS, JUPITER]) => HELPED,
        true => STIRRED,
        false if has([MARS, SATURN]) => -PRESSED,
        false if far => -STIRRED,
        false if has([VENUS, JUPITER]) => -OVERDONE,
        false => -STIRRED,
    }
}

/// What the sky of a day says of a plan, and whether the books hold the day
/// back from being a good one whatever else it has.
fn sky_says(plan: &Plan, sky: &Sky, day: &DaySky, offset: i64) -> (Vec<Found>, bool) {
    let (mut says, mut held) = (Vec::new(), false);
    // The Moon's light.
    let apart = norm(day.noon[MOON] - day.noon[SUN]);
    let dark = apart > 360. - HIDES.0 || apart < HIDES.1;
    match plan.wants {
        Wants::Growth | Wants::Pleasure if dark => says.push(found(
            Kind::Moon,
            -DARK,
            "The Moon is too close to the Sun to be seen. Beginnings wait a day or two.",
        )),
        Wants::Growth | Wants::Pleasure if apart < 180. => says.push(found(
            Kind::Moon,
            GROWING,
            "The Moon is growing, which helps anything you want to grow.",
        )),
        Wants::Growth | Wants::Pleasure => says.push(found(
            Kind::Moon,
            -WANING,
            "The Moon is waning, better for finishing than for beginning.",
        )),
        Wants::Quiet if dark => says.push(found(
            Kind::Moon,
            2.,
            "The Moon is dark. These are the quietest days of the month.",
        )),
        Wants::Quiet if apart >= 180. => says.push(found(
            Kind::Moon,
            if apart >= 270. { 1.5 } else { 1. },
            "The Moon is waning, a time to slow down.",
        )),
        _ => {}
    }
    // The Moon with nothing left to do in its sign.
    if let Some((from, until, sign)) = day.idle {
        let share = (until - from) as f64 / (WAKE.1 - WAKE.0) as f64;
        let whole = share >= 0.75;
        match plan.wants {
            _ if share < 0.2 => {}
            Wants::Quiet => says.push(found(
                Kind::Moon,
                2. * share,
                "For part of the day the Moon makes no contact in its sign, so nothing pulls at you.",
            )),
            Wants::Pleasure => says.push(found(
                Kind::Moon,
                STEADY * share,
                "For part of the day the Moon makes no contact in its sign. The old books call that a good time to feast.",
            )),
            _ if EASES.contains(&sign) => says.push(found(
                Kind::Moon,
                -IDLE * EASED * share,
                format!(
                    "For part of the day the Moon makes no contact in its sign. In {} the old books mind that less.",
                    eph::SIGNS[sign]
                ),
            )),
            _ => {
                held |= whole;
                says.push(found(
                    Kind::Moon,
                    -IDLE * share,
                    if whole {
                        "Nearly all day the Moon makes no contact in its sign. What begins now tends to come to nothing."
                    } else {
                        "For part of the day the Moon makes no contact in its sign. What begins then tends to come to nothing."
                    },
                ));
            }
        }
    }
    // What the Moon comes to.
    let (mut kind, mut harsh) = (0., 0.);
    let span = day.start + MOON_FROM..day.start + DAY_MS;
    for meeting in sky.meetings.iter().filter(|m| span.contains(&m.at)) {
        let Some((counts, brings)) = meets(plan, meeting.planet, meeting.stand) else {
            continue;
        };
        let counts = counts * meeting.grade;
        let room = if counts > 0. { &mut kind } else { &mut harsh };
        let counted = counts.abs().min(MOON_MOST - *room);
        if counted < WORTH {
            continue;
        }
        *room += counted;
        says.push(found(
            Kind::Moon,
            counted.copysign(counts),
            format!(
                "The Moon {} {} {}. {brings}",
                meeting.stand.verb(),
                the(meeting.planet, false),
                part(meeting.at, offset)
            ),
        ));
    }
    if plan.wants != Wants::Quiet && (195.0..225.).contains(&day.noon[MOON]) {
        says.push(found(
            Kind::Moon,
            -BURNT,
            "The Moon is on the burnt way, from the middle of Libra to the middle of Scorpio. The old books begin nothing there.",
        ));
    }
    // The planet of the matter.
    for &(planet, forbids) in plan.backward {
        if day.speed[planet] >= 0. {
            continue;
        }
        held |= forbids;
        says.push(found(
            Kind::Sky,
            -if forbids { BACKWARD.0 } else { BACKWARD.1 },
            match planet {
                MERCURY => "Mercury is retrograde. Words, papers and tickets go wrong more easily.",
                VENUS => "Venus is retrograde. Hearts look back, not ahead.",
                _ => "Mars is retrograde. Drive runs low and new things stall.",
            },
        ));
    }
    // The planet of the matter hidden by the Sun. One going backward has
    // been counted already.
    for &(planet, _) in plan.backward {
        let apart = wrap(day.noon[planet] - day.noon[SUN]).abs();
        if apart >= HIDDEN || day.speed[planet] < 0. {
            continue;
        }
        let stays = lasts(day.speed[planet] - day.speed[SUN]);
        says.push(found(
            Kind::Sky,
            -BACKWARD.1 * (1. - apart / HIDDEN / 2.) * stays,
            match planet {
                MERCURY => "Mercury is too close to the Sun to be seen. Details slip more easily.",
                VENUS => "Venus is too close to the Sun to be seen. Affection is harder to show.",
                _ => "Mars is too close to the Sun to be seen. Drive burns out quickly.",
            },
        ));
    }
    for pair in plan.sky {
        let (one, other) = pair.of;
        let parting = day.speed[one] - day.speed[other];
        let near = ANGLES.iter().find_map(|shape| {
            let off = wrap(day.noon[one] - day.noon[other] - shape.degrees);
            (off.abs() <= STAR_ORB).then(|| {
                let close = 1. - off.abs() / STAR_ORB;
                (
                    shape.stand,
                    close * weighs(shape.degrees) * left(off, parting),
                )
            })
        });
        let Some((stand, close)) = near else {
            continue;
        };
        let Some((helps, brings)) = pair.brings(stand) else {
            continue;
        };
        let counts = held_by(pair.of, helps) * close * lasts(parting);
        if counts.abs() < WORTH {
            continue;
        }
        says.push(found(
            Kind::Sky,
            counts,
            format!(
                "{} {} {} in the sky. {brings}",
                the(one, true),
                stand.verb(),
                the(other, false)
            ),
        ));
    }
    // The kind of sign the Moon is in: cardinal, fixed, then mutable.
    if let Some(pace) = plan.pace {
        let sign = (day.noon[MOON] / 30.) as usize % 12;
        let name = eph::SIGNS[sign];
        match (pace, sign % 3) {
            (Pace::Lasting, 1) => says.push(found(
                Kind::Moon,
                STEADY,
                format!("The Moon is in {name}, a fixed sign. What begins now tends to last."),
            )),
            (Pace::Lasting, 0) => says.push(found(
                Kind::Moon,
                -STEADY / 2.,
                format!("The Moon is in {name}, a moving sign. What begins now changes quickly."),
            )),
            (Pace::Quick, 0) => says.push(found(
                Kind::Moon,
                STEADY,
                format!("The Moon is in {name}, a moving sign. Things go quickly."),
            )),
            (Pace::Quick, 1) => says.push(found(
                Kind::Moon,
                -STEADY,
                format!(
                    "The Moon is in {name}, a fixed sign. The old books hold journeys back there."
                ),
            )),
            _ => {}
        }
    }
    (says, held)
}
// ── The chart ───────────────────────────────────────────────────────────────

/// A moment the Moon stands at an exact angle to a point of a chart.
#[derive(Clone, Copy)]
struct Touch {
    at: i64,
    /// Index into the person's `spots`.
    spot: usize,
    stand: Stand,
    /// How much the angle counts beside the others.
    grade: f64,
}
/// A point of a chart a plan reads: which of `POINTS` it is, where it is,
/// how much it is the matter, the house of the plan it rules there, and
/// whether it is the plan's own or one every plan reads.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    point: usize,
    at: f64,
    share: f64,
    rules: Option<usize>,
    own: bool,
}
impl Spot {
    /// "Venus", or "Mars, the ruler of your seventh house".
    fn named(&self, whose: &str) -> String {
        let name = POINTS[self.point].0;
        match self.rules {
            Some(house) => format!("{name}, the ruler of {whose} {} house", HOUSES[house - 1].0),
            None => name.to_owned(),
        }
    }
}
/// Someone a day is chosen for.
struct Person {
    /// Where each of `POINTS` is in the chart. Without the hour of birth the
    /// ones that need it are left out.
    points: [Option<f64>; 9],
    /// The points the plan reads, the planets that rule its houses among them.
    spots: Vec<Spot>,
    /// The houses, with the hour of birth.
    cusps: Option<Vec<f64>>,
    /// The Moon's contacts with those points.
    moon: Vec<Touch>,
}
impl Person {
    fn of(chart: &eph::Chart, hour_known: bool, plan: &Plan, sky: &Sky, span: (i64, i64)) -> Self {
        let mut points = [None; 9];
        for (place, (name, _)) in points.iter_mut().zip(POINTS) {
            if hour_known || !NEEDS_HOUR.contains(&name) {
                *place = Some(chart.longitude(name));
            }
        }
        let cusps = hour_known.then(|| chart.house_cusps.clone());
        let spots = spots(plan, &points, cusps.as_deref());
        // The Moon says enough of every day already: its hours are read on
        // the plan's own points.
        let mut moon = Vec::new();
        for (spot, read) in spots.iter().enumerate().filter(|(_, read)| read.own) {
            let touches = sky.touches(read.at, span.0, span.1);
            moon.extend(touches.into_iter().map(|(at, stand, grade)| Touch {
                at,
                spot,
                stand,
                grade,
            }));
        }
        moon.sort_by_key(|touch| touch.at);
        Self {
            points,
            spots,
            cusps,
            moon,
        }
    }
}
/// The points of a chart a plan reads: the ones the matter touches in any
/// chart, the planets that rule the plan's houses in this one, and the ones
/// that speak of any day. A house is ruled by the planet of the sign it
/// begins in, so the same plan reads different points in different charts.
/// That needs the hour of birth.
fn spots(plan: &Plan, points: &[Option<f64>; 9], cusps: Option<&[f64]>) -> Vec<Spot> {
    let mut spots: Vec<Spot> = plan
        .points
        .iter()
        .filter_map(|&(point, share)| {
            Some(Spot {
                point,
                at: points[point]?,
                share,
                rules: None,
                own: true,
            })
        })
        .collect();
    for (&house, share) in plan.houses.iter().zip(RULES) {
        let Some(cusp) = cusps.and_then(|cusps| cusps.get(house - 1)) else {
            continue;
        };
        let lord = LORDS[(norm(*cusp) / 30.) as usize % 12];
        let Some(at) = points[lord] else {
            continue;
        };
        match spots.iter_mut().find(|spot| spot.point == lord) {
            // The first house it rules is the one it is named for.
            Some(spot) => {
                spot.share = spot.share.max(share);
                spot.rules.get_or_insert(house);
            }
            None => spots.push(Spot {
                point: lord,
                at,
                share,
                rules: Some(house),
                own: true,
            }),
        }
    }
    for point in ANY_DAY {
        let (Some(at), false) = (points[point], spots.iter().any(|spot| spot.point == point))
        else {
            continue;
        };
        spots.push(Spot {
            point,
            at,
            share: ANYWAY,
            rules: None,
            own: false,
        });
    }
    spots
}

/// How much a planet of the sky at an angle to a point of the chart counts,
/// for a plan or against it. Venus and Jupiter help unless they test, Mars
/// and Saturn harm unless they flow, and most where they stand on the point
/// itself, and the lights and Mercury go by the angle. On a point they take
/// after it, with two exceptions from Lilly's list of a planet come to
/// another's place: Mercury on Saturn's brings profit, and the Moon on the
/// Sun's is a day of hazards where later books call it an easy one, so it is
/// left unread.
fn touch(planet: usize, point: &str, stand: Stand) -> f64 {
    let kind = matches!(planet, VENUS | JUPITER);
    let light = matches!(planet, SUN | MOON | MERCURY);
    let harsh = matches!(planet, MARS | SATURN);
    match stand {
        Stand::Meets if planet == MOON && point == "Sun" => 0.,
        Stand::Meets if planet == MERCURY && point == "Saturn" => 1.,
        Stand::Flows if kind => 2.,
        Stand::Flows if light => 1.2,
        Stand::Flows => 0.6,
        Stand::Tests if kind => -0.5,
        Stand::Tests if light => -1.2,
        Stand::Tests if harsh => -2.2,
        Stand::Tests => -1.6,
        Stand::Meets if kind => 2.,
        Stand::Meets if light && matches!(point, "Mars" | "Saturn") => -1.,
        Stand::Meets if light => 1.,
        Stand::Meets if harsh => -2.2,
        Stand::Meets => -1.2,
    }
}

/// How much a contact says about one day, by how many degrees a day the two
/// in it part: all of it from a degree a day, less the longer it stays.
fn lasts(speed: f64) -> f64 {
    speed.abs().clamp(SLOW_SHARE, 1.)
}

/// What a planet of the sky other than the Moon brings to a point it helps
/// or harms, for a plan.
fn brings(plan: &Plan, planet: usize, helps: bool) -> &'static str {
    let of = match planet {
        SUN => plan.brings[0],
        MERCURY..=SATURN => plan.brings[planet - 1],
        _ if plan.wants == Wants::Quiet => FAR_QUIET_BRINGS[(planet - URANUS).min(2)],
        _ => FAR_BRINGS[(planet - URANUS).min(2)],
    };
    if helps { of.0 } else { of.1 }
}

/// What a planet of the sky does to a point of the chart goes by how the
/// two stood at birth. Ptolemy: a planet that stood well to a place does it
/// good when it comes at an easy angle, and one that stood against it does
/// harm at a hard angle and none at the others. The angle at birth is read
/// with the reach a comparison of two charts gives it.
fn born(person: &Person, planet: usize, spot: &Spot, helps: bool) -> f64 {
    if planet > SATURN || planet == spot.point {
        return 1.;
    }
    let Some(then) = person.points[planet] else {
        return 1.;
    };
    match compare::standing(then, spot.at) {
        Some(("sextile" | "trine", _)) if helps => KIN,
        Some(("square" | "opposition", _)) if helps => ESTRANGED,
        Some(("square" | "opposition", _)) => KIN,
        _ => 1.,
    }
}

/// The angle a planet of the sky stands at to a place of a chart at noon,
/// and how much of it there is: from nothing at the edge of its reach to all
/// of it when exact, by what the angle counts beside the others, and less
/// once it is past.
fn near(day: &DaySky, planet: usize, place: f64) -> Option<(Stand, f64)> {
    let reach = if planet < MARS {
        TOUCH_ORB.0
    } else {
        TOUCH_ORB.1
    };
    ANGLES.iter().find_map(|shape| {
        let off = wrap(day.noon[planet] - place - shape.degrees);
        (off.abs() <= reach).then(|| {
            let close = 1. - off.abs() / reach;
            let counts = close * weighs(shape.degrees) * left(off, day.speed[planet]);
            (shape.stand, counts)
        })
    })
}

/// What the day does to the points of a chart the plan reads. `whose` is
/// "your" of the member's chart and "their" of a friend's.
fn chart_says(plan: &Plan, person: &Person, day: &DaySky, offset: i64, whose: &str) -> Vec<Found> {
    let mut says = Vec::new();
    // Lilly: Venus or Jupiter at the start of the house of the matter, or at
    // an easy angle to it, make the day apt for it. Mars and Saturn are read
    // there the way he reads them on the angles: on it, or at a hard angle.
    // The first house starts at the Ascendant and the tenth at the Midheaven,
    // which every plan reads. A house starts opposite the sixth from it, the
    // seventh opposite the Ascendant and the fourth opposite the Midheaven,
    // so a planet read at one start is not read again across from it.
    let mut at_the_start: Vec<(usize, usize)> = Vec::new();
    let starts = person.cusps.iter().flat_map(|cusps| {
        let houses = plan.houses.iter().zip(RULES);
        houses.filter_map(|(&house, share)| Some((house, share, *cusps.get(house - 1)?)))
    });
    for (house, share, start) in starts.filter(|(house, ..)| !matches!(house, 1 | 10)) {
        for planet in [VENUS, MARS, JUPITER, SATURN] {
            let across =
                |&(read, there): &(usize, usize)| read == planet && there.abs_diff(house) == 6;
            if at_the_start.iter().any(across) {
                continue;
            }
            let Some((stand, close)) = near(day, planet, start) else {
                continue;
            };
            let kind = matches!(planet, VENUS | JUPITER);
            if (stand == Stand::Flows && !kind) || (stand == Stand::Tests && kind) {
                continue;
            }
            let counts =
                TOUCHES * touch(planet, "", stand) * share * close * lasts(day.speed[planet]);
            if counts.abs() < WORTH {
                continue;
            }
            let (ordinal, area) = HOUSES[house - 1];
            let stands = match stand {
                Stand::Meets => "is at the start of",
                stand => stand.verb(),
            };
            says.push(
                found(
                    Kind::Chart,
                    counts,
                    format!(
                        "{} {stands} {whose} {ordinal} house, the house of {area}. {}",
                        the(planet, true),
                        brings(plan, planet, counts > 0.)
                    ),
                )
                .by(planet),
            );
            at_the_start.push((planet, house));
        }
    }
    for planet in (0..10).filter(|planet| *planet != MOON) {
        let lasts = lasts(day.speed[planet]);
        for spot in &person.spots {
            let across = match spot.point {
                ASCENDANT => 7,
                MIDHEAVEN => 4,
                _ => 0,
            };
            if at_the_start.contains(&(planet, across)) {
                continue;
            }
            let Some((stand, close)) = near(day, planet, spot.at) else {
                continue;
            };
            let counts =
                TOUCHES * touch(planet, POINTS[spot.point].0, stand) * spot.share * close * lasts;
            let counts = counts * born(person, planet, spot, counts > 0.);
            if counts.abs() < WORTH {
                continue;
            }
            says.push(
                found(
                    Kind::Chart,
                    counts,
                    format!(
                        "{} {} {whose} {}. {}",
                        the(planet, true),
                        stand.verb(),
                        spot.named(whose),
                        brings(plan, planet, counts > 0.)
                    ),
                )
                .by(planet),
            );
        }
    }
    let span = day.start + MOON_FROM..day.start + DAY_MS;
    for touched in person.moon.iter().filter(|t| span.contains(&t.at)) {
        let spot = &person.spots[touched.spot];
        let counts = touch(MOON, POINTS[spot.point].0, touched.stand)
            * spot.share
            * MOON_SHARE
            * touched.grade;
        if counts == 0. {
            continue;
        }
        says.push(
            found(
                Kind::Moon,
                counts,
                format!(
                    "The Moon {} {whose} {} {}.",
                    touched.stand.verb(),
                    POINTS[spot.point].0,
                    part(touched.at, offset)
                ),
            )
            .by(MOON),
        );
    }
    if let Some(cusps) = &person.cusps {
        let house = eph::house(day.noon[MOON], cusps);
        if let Some(place) = plan.houses.iter().position(|h| *h == house) {
            let (ordinal, area) = HOUSES[house - 1];
            says.push(found(
                Kind::Moon,
                if place == 0 { HOUSE } else { HOUSE * 0.8 },
                format!("The Moon passes through {whose} {ordinal} house, the house of {area}."),
            ));
        }
    }
    says
}

// ── Two charts ──────────────────────────────────────────────────────────────

/// A contact between the member's chart and a friend's that speaks of the
/// plan: where its two ends are, how they stand, how telling it is, whether
/// it helps, and what it is.
struct Bond {
    /// Indices into `POINTS`, and the places: the member's, then the friend's.
    mine: (usize, f64),
    theirs: (usize, f64),
    stand: Stand,
    close: f64,
    helps: bool,
    brings: &'static str,
}
impl Bond {
    /// "Your Venus flows to their Mars. You want each other in ways that fit."
    fn text(&self) -> String {
        format!(
            "Your {} {} their {}. {}",
            POINTS[self.mine.0].0,
            self.stand.verb(),
            POINTS[self.theirs.0].0,
            self.brings
        )
    }
}
/// The contacts between two charts a plan reads, the most telling first: by
/// how close to exact one is, and by how early the plan's list has it, down
/// to half for the last. They are counted as a comparison of the two charts
/// counts them, so a plan names nothing a comparison would not.
fn bonds(plan: &Plan, me: &Person, friend: &Person) -> Vec<Bond> {
    let mut found = Vec::new();
    for (place, pair) in plan.bonds.iter().enumerate() {
        let first = 1. - place as f64 / plan.bonds.len() as f64 / 2.;
        let (one, other) = pair.of;
        let ways = [Some((one, other)), (one != other).then_some((other, one))];
        for (mine, theirs) in ways.into_iter().flatten() {
            let (Some(here), Some(there)) = (me.points[mine], friend.points[theirs]) else {
                continue;
            };
            let Some((angle, close)) = compare::standing(here, there) else {
                continue;
            };
            let stand = match angle {
                "conjunction" => Stand::Meets,
                "sextile" | "trine" => Stand::Flows,
                _ => Stand::Tests,
            };
            let Some((helps, brings)) = pair.brings(stand) else {
                continue;
            };
            found.push(Bond {
                mine: (mine, here),
                theirs: (theirs, there),
                stand,
                close: close * first,
                helps,
                brings,
            });
        }
    }
    found.sort_by(|a, b| b.close.total_cmp(&a.close));
    found
}
/// The planets of the sky that stand on a contact between the two charts
/// that day: on both of its ends at once, and for the plan at both or
/// against it at both.
fn between(bonds: &[Bond], day: &DaySky) -> Vec<Found> {
    let mut says = Vec::new();
    for bond in bonds {
        for planet in (0..10).filter(|planet| *planet != MOON) {
            let (Some(here), Some(there)) = (
                near(day, planet, bond.mine.1),
                near(day, planet, bond.theirs.1),
            ) else {
                continue;
            };
            let (mine, theirs) = (POINTS[bond.mine.0].0, POINTS[bond.theirs.0].0);
            let (to_me, to_them) = (
                touch(planet, mine, here.0) * here.1,
                touch(planet, theirs, there.0) * there.1,
            );
            if (to_me > 0.) != (to_them > 0.) {
                continue;
            }
            let counts = BOND * to_me.abs().min(to_them.abs()) * lasts(day.speed[planet]);
            if counts < WORTH {
                continue;
            }
            let subject = the(planet, true);
            says.push(if to_me > 0. {
                found(
                    Kind::Between,
                    counts,
                    format!(
                        "{subject} reaches your {mine} and their {theirs} at once. It brings out the best between you."
                    ),
                )
            } else {
                found(
                    Kind::Between,
                    -counts,
                    format!(
                        "{subject} presses on your {mine} and their {theirs} at once. It strains what is between you."
                    ),
                )
            });
        }
    }
    says
}

// ── The hours ───────────────────────────────────────────────────────────────

/// A stretch of a day that suits the plan best.
#[derive(Debug, PartialEq, Serialize)]
struct Hours {
    from: String,
    until: String,
    /// "The hour of Venus", or "While the Moon comes to your Venus".
    note: String,
}
/// A moment brought to the nearest five minutes.
fn rounded(at: i64) -> i64 {
    const FIVE: i64 = 300_000;
    (at + FIVE / 2).div_euclid(FIVE) * FIVE
}
/// The best hours of a day: the ones in which the Moon comes to a point of
/// the chart the plan touches, and the planetary hours of the plan's planet at
/// `place`, both within the waking day and out of the Moon's idle stretch.
fn best_hours(
    plan: &Plan,
    person: &Person,
    day: &DaySky,
    place: Option<(f64, f64)>,
    offset: i64,
) -> Vec<Hours> {
    if plan.hours.is_empty() {
        return Vec::new();
    }
    let (wake, sleep) = (day.start + WAKE.0, day.start + WAKE.1);
    let mut hours = Vec::new();
    let spot = |t: &Touch| &person.spots[t.spot];
    let kind = |t: &&Touch| touch(MOON, POINTS[spot(t).point].0, t.stand) * spot(t).share;
    let coming = person
        .moon
        .iter()
        .filter(|t| (wake..sleep).contains(&t.at) && kind(t) > 0.)
        .max_by(|a, b| kind(a).total_cmp(&kind(b)));
    if let Some(touched) = coming {
        // On the hour by the member's clock, from two hours before, while
        // the Moon comes closer, to the hour it is exact.
        let floor = |at: i64| (at + offset).div_euclid(HOUR_MS) * HOUR_MS - offset;
        let from = floor(touched.at - 2 * HOUR_MS).max(wake);
        let until = floor(touched.at + HOUR_MS - 1).min(sleep);
        if until - from >= HOUR_MS {
            hours.push((
                from,
                until,
                format!(
                    "While the Moon comes to your {}",
                    POINTS[spot(touched).point].0
                ),
            ));
        }
    }
    if let Some((latitude, longitude)) = place {
        // The hours before sunrise still belong to the day before.
        let days = [day.date.pred_opt(), Some(day.date)];
        let all: Vec<(usize, i64, i64)> = days
            .into_iter()
            .flatten()
            .filter_map(|date| planet_hours(date, latitude, longitude))
            .flatten()
            .filter_map(|(planet, start, end)| {
                let planet = eph::PLANETS.iter().position(|name| *name == planet)?;
                let (from, until) = (
                    start.timestamp_millis().max(wake),
                    end.timestamp_millis().min(sleep),
                );
                let idle = day.idle.map_or(0, |(idle_from, idle_until, _)| {
                    (until.min(idle_until) - from.max(idle_from)).max(0)
                });
                (until - from >= HOUR_MS / 2 && idle * 2 <= until - from)
                    .then_some((planet, from, until))
            })
            .collect();
        let suits = plan
            .hours
            .iter()
            .map(|wanted| all.iter().filter(move |(planet, ..)| planet == wanted))
            .map(|found| found.take(2).collect::<Vec<_>>())
            .find(|found| !found.is_empty());
        for &(planet, from, until) in suits.into_iter().flatten() {
            hours.push((
                rounded(from),
                rounded(until),
                format!("The hour of {}", the(planet, false)),
            ));
        }
    }
    hours.sort_by_key(|(from, ..)| *from);
    hours
        .into_iter()
        .map(|(from, until, note)| Hours {
            from: iso(from),
            until: iso(until),
            note,
        })
        .collect()
}

// ── The answer ──────────────────────────────────────────────────────────────

/// What a day is for the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
enum Grade {
    Avoid,
    Fair,
    Good,
}
fn grade(total: f64, held: bool) -> Grade {
    if total <= AVOID {
        Grade::Avoid
    } else if total >= GOOD && !held {
        Grade::Good
    } else {
        Grade::Fair
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Tone {
    Helps,
    Harms,
}
#[derive(Debug, PartialEq, Serialize)]
struct Reason {
    text: String,
    tone: Tone,
}
/// The stretch of a waking day in which the Moon makes no contact.
#[derive(Debug, PartialEq, Serialize)]
struct Idle {
    from: String,
    until: String,
}
/// What the day is for a friend: the word, and why. The reasons are what
/// the sky does to their chart that day and to what ties it to the member's.
#[derive(Debug, PartialEq, Serialize)]
struct FriendDay {
    id: String,
    grade: Grade,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reasons: Vec<Reason>,
}
/// What ties the member's chart to a friend's for the plan, whatever the day.
#[derive(Debug, PartialEq, Serialize)]
struct Company {
    id: String,
    ties: Vec<Reason>,
}
/// A planet of the sky that reaches the member's chart and a friend's on the
/// same day, for the plan in both or against it in both.
#[derive(Debug, PartialEq, Serialize)]
struct Together {
    planet: &'static str,
    tone: Tone,
    /// The friends whose chart it reaches too.
    friends: Vec<String>,
}
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    /// For everyone it is chosen with: the day of the one it suits least.
    grade: Grade,
    /// "A good day for a date".
    label: String,
    /// Whether the day is over where the member is.
    past: bool,
    /// Its place among the month's best days left, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    rank: Option<usize>,
    /// What the day is for the member alone, when it is chosen with friends.
    #[serde(skip_serializing_if = "Option::is_none")]
    you: Option<Grade>,
    /// Why, for the member: the strongest reasons first.
    reasons: Vec<Reason>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hours: Vec<Hours>,
    #[serde(skip_serializing_if = "Option::is_none")]
    idle: Option<Idle>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    friends: Vec<FriendDay>,
    /// What ties the day to the member and a friend at once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    together: Vec<Together>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    success: bool,
    purpose: Purpose,
    name: &'static str,
    about: &'static str,
    year: i32,
    month: u32,
    days: Vec<Day>,
    /// The best days left of the month, the best first.
    best: Vec<String>,
    /// Where the planetary hours are counted from the Sun.
    #[serde(skip_serializing_if = "Option::is_none")]
    hours_at: Option<&'static str>,
    /// For each friend whose chart meets the member's in a way the plan
    /// reads: how.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    company: Vec<Company>,
}

/// A chart a day is chosen for, and whose it is.
struct Chosen {
    /// A friend's account, or `None` for the member who asks.
    friend: Option<String>,
    chart: eph::Chart,
    hour_known: bool,
}
/// What is asked, once checked.
struct Plea {
    purpose: Purpose,
    year: i32,
    month: u32,
    /// Milliseconds the member's clock is ahead of UTC.
    offset: i64,
    /// Where the hours are counted, and what that place is called.
    place: Option<((f64, f64), &'static str)>,
    now: i64,
}

impl Plea {
    /// The stretch of sky the month is read from: its days by the member's
    /// clock, and enough on either side to know when the Moon came into the
    /// sign it is in on the first day and when it leaves the last one's.
    fn span(&self) -> Option<(i64, i64)> {
        let (first, last) = bounds(self.year, self.month)?;
        let midnight = |date: NaiveDate| date.and_time(NaiveTime::MIN).and_utc().timestamp_millis();
        Some((
            midnight(first) - self.offset - MARGIN_MS,
            midnight(last) - self.offset + DAY_MS + MARGIN_MS,
        ))
    }
}

/// The planets of the sky that reach the member's chart and a friend's on the
/// same day, the ones that reach most of them first. `nets` is what each
/// planet comes to for each of `people` that day.
fn together(people: &[Chosen], nets: &[[f64; 10]]) -> Vec<Together> {
    let me = people.iter().position(|chosen| chosen.friend.is_none());
    let Some(mine) = me.and_then(|me| nets.get(me)) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for tone in [Tone::Helps, Tone::Harms] {
        for (planet, name) in eph::PLANETS.into_iter().enumerate() {
            let reaches = |net: &[f64; 10]| match tone {
                Tone::Helps => net[planet] >= WORTH,
                Tone::Harms => net[planet] <= -WORTH,
            };
            if !reaches(mine) {
                continue;
            }
            let friends: Vec<String> = people
                .iter()
                .zip(nets)
                .filter(|(_, net)| reaches(net))
                .filter_map(|(chosen, _)| chosen.friend.clone())
                .collect();
            if !friends.is_empty() {
                found.push(Together {
                    planet: name,
                    tone,
                    friends,
                });
            }
        }
    }
    found.sort_by_key(|tie| std::cmp::Reverse(tie.friends.len()));
    found
}

/// The days of a month for a plan, for the member and the friends it is
/// chosen with.
fn read(path: &Path, plea: &Plea, people: &[Chosen]) -> Result<Answer> {
    let plan = plea.purpose.plan();
    let (first, last) = bounds(plea.year, plea.month).ok_or(Error::Invalid)?;
    let span = plea.span().ok_or(Error::Invalid)?;
    let sky = Sky::over(path, span.0, span.1).ok_or(Error::Unavailable)?;
    let persons: Vec<Person> = people
        .iter()
        .map(|chosen| Person::of(&chosen.chart, chosen.hour_known, plan, &sky, span))
        .collect();
    // What ties each friend's chart to the member's, in `people`'s order.
    let me = people.iter().position(|chosen| chosen.friend.is_none());
    let tied: Vec<Vec<Bond>> = people
        .iter()
        .zip(&persons)
        .map(|(chosen, person)| match (me, &chosen.friend) {
            (Some(me), Some(_)) => bonds(plan, &persons[me], person),
            _ => Vec::new(),
        })
        .collect();
    let today = (plea.now + plea.offset).div_euclid(DAY_MS) * DAY_MS - plea.offset;
    let mut days = Vec::new();
    // What each day comes to for the one it suits least, to rank them by.
    let mut totals = Vec::new();
    for date in first.iter_days().take_while(|date| *date <= last) {
        let day = sky.day(date, plea.offset).ok_or(Error::Unavailable)?;
        let (shared, held) = sky_says(plan, &sky, &day, plea.offset);
        let common: f64 = shared.iter().map(|found| found.counts).sum();
        let (mut mine, mut friends, mut nets) = (Vec::new(), Vec::new(), Vec::new());
        let (mut least, mut worst, mut own) = (f64::INFINITY, Grade::Good, None);
        // What stands on the contacts between the charts that day.
        let mut ties = 0.;
        for ((chosen, person), bonds) in people.iter().zip(&persons).zip(&tied) {
            let whose = if chosen.friend.is_some() {
                "their"
            } else {
                "your"
            };
            let mut says = chart_says(plan, person, &day, plea.offset, whose);
            let total = common + says.iter().map(|found| found.counts).sum::<f64>();
            let mut net = [0.; 10];
            for found in &says {
                if let Some(planet) = found.by {
                    net[planet] += found.counts;
                }
            }
            nets.push(net);
            let is = grade(total, held);
            (least, worst) = (least.min(total), worst.min(is));
            match &chosen.friend {
                Some(id) => {
                    let lit = between(bonds, &day);
                    ties += lit.iter().map(|found| found.counts).sum::<f64>();
                    says.extend(lit);
                    friends.push(FriendDay {
                        id: id.clone(),
                        grade: is,
                        reasons: shown(says, OF_A_FRIEND, 1),
                    });
                }
                None => (mine, own) = (says, Some(is)),
            }
        }
        let reasons = shown(shared.into_iter().chain(mine).collect(), REASONS, OF_A_KIND);
        let past = day.start < today;
        let hours = match persons.first() {
            Some(me) if !past && worst != Grade::Avoid => {
                best_hours(plan, me, &day, plea.place.map(|p| p.0), plea.offset)
            }
            _ => Vec::new(),
        };
        // A day that ties the charts together comes before one that does not.
        let mut together = together(people, &nets);
        ties += together
            .iter()
            .map(|tie| match tie.tone {
                Tone::Helps => TOGETHER,
                Tone::Harms => -TOGETHER,
            })
            .sum::<f64>();
        together.truncate(TOGETHERS);
        totals.push(least + ties.clamp(-2. * TOGETHER, 2. * TOGETHER));
        days.push(Day {
            date: date.to_string(),
            grade: worst,
            label: match worst {
                Grade::Good => format!("A good day for {}", plan.of),
                Grade::Fair => format!("A fair day for {}", plan.of),
                Grade::Avoid => format!("Not the day for {}", plan.of),
            },
            past,
            rank: None,
            you: own.filter(|_| !friends.is_empty()),
            reasons,
            idle: day.idle.map(|(from, until, _)| Idle {
                from: iso(from),
                until: iso(until),
            }),
            hours,
            friends,
            together,
        });
    }
    let mut left: Vec<usize> = (0..days.len())
        .filter(|i| !days[*i].past && days[*i].grade != Grade::Avoid)
        .collect();
    left.sort_by(|a, b| {
        (days[*b].grade, totals[*b])
            .partial_cmp(&(days[*a].grade, totals[*a]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    left.truncate(BEST);
    for (place, i) in left.iter().enumerate() {
        days[*i].rank = Some(place + 1);
    }
    let timed = days.iter().any(|day| {
        day.hours
            .iter()
            .any(|hours| hours.note.starts_with("The hour"))
    });
    Ok(Answer {
        success: true,
        purpose: plea.purpose,
        name: plan.name,
        about: plan.about,
        year: plea.year,
        month: plea.month,
        best: left.iter().map(|i| days[*i].date.clone()).collect(),
        days,
        hours_at: plea.place.filter(|_| timed).map(|place| place.1),
        company: people
            .iter()
            .zip(&tied)
            .filter_map(|(chosen, bonds)| {
                let id = chosen.friend.clone().filter(|_| !bonds.is_empty())?;
                Some(Company {
                    id,
                    ties: bonds
                        .iter()
                        .take(BONDS)
                        .map(|bond| Reason {
                            text: bond.text(),
                            tone: if bond.helps { Tone::Helps } else { Tone::Harms },
                        })
                        .collect(),
                })
            })
            .collect(),
    })
}

// ── The request ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    year: i32,
    month: u32,
    purpose: Purpose,
    /// How many minutes the member's clock is ahead of UTC.
    #[serde(default)]
    offset: i32,
    /// The friends the day is chosen with. Each has agreed with the member to
    /// compare charts.
    #[serde(default)]
    friends: Vec<String>,
    /// Where the member is, rounded by the app, for the hours. Never stored.
    latitude: Option<f64>,
    longitude: Option<f64>,
}
impl Asked {
    /// Whether everything asked is something that can be answered.
    fn sound(&self, id: &str, now: DateTime<Utc>) -> bool {
        let months = |year: i32, month: u32| year * 12 + month as i32 - 1;
        let ahead = months(self.year, self.month) - months(now.year(), now.month());
        let place = match (self.latitude, self.longitude) {
            (Some(latitude), Some(longitude)) => {
                (-90.0..=90.).contains(&latitude) && (-180.0..=180.).contains(&longitude)
            }
            (None, None) => true,
            _ => false,
        };
        let known = |friend: &String| {
            (1..=64).contains(&friend.len())
                && friend != id
                && self.friends.iter().filter(|other| *other == friend).count() == 1
        };
        (1..=12).contains(&self.month)
            && (-1..=MONTHS_AHEAD).contains(&ahead)
            && (-840..=840).contains(&self.offset)
            && place
            && self.friends.len() <= FRIENDS
            && self.friends.iter().all(known)
    }
}

/// The births a day is chosen from: the member's own, and those of the
/// friends named who are friends of the member and have both said yes to
/// comparing their charts, as the social service keeps it. One statement
/// asks and reads, so no friend's birth leaves the database without the yes,
/// and of no account anything but its birth.
async fn births(s: &Platform, id: &str, friends: &[String]) -> Result<Vec<User>> {
    const BIRTH: &str = "jsonb_build_object('id',u.id,'birth_date',u.birth_date,'birth_time',u.birth_time,'birth_latitude',u.birth_latitude,'birth_longitude',u.birth_longitude,'birth_timezone_offset',u.birth_timezone_offset)";
    let births: Vec<Value> = if friends.is_empty() {
        sqlx::query_scalar(&format!("SELECT {BIRTH} FROM users u WHERE u.id=$1"))
            .bind(id)
            .fetch_all(&s.db.pool)
            .await?
    } else {
        sqlx::query_scalar(&format!(
            "SELECT {BIRTH} FROM users u WHERE u.id=$1 OR (u.id=ANY($2) AND EXISTS (SELECT 1 FROM friendships f WHERE ((f.requester_id=$1 AND f.addressee_id=u.id) OR (f.requester_id=u.id AND f.addressee_id=$1)) AND f.status='accepted') AND EXISTS (SELECT 1 FROM synastry_consents c WHERE c.user_lo=LEAST($1::varchar,u.id) AND c.user_hi=GREATEST($1::varchar,u.id) AND c.status='accepted'))"
        ))
        .bind(id)
        .bind(friends)
        .fetch_all(&s.db.pool)
        .await?
    };
    Ok(births.into_iter().map(|data| User { data }).collect())
}

/// What a request comes to: the days, or why there are none.
#[derive(Clone)]
enum Outcome {
    Days(Value),
    Refused(StatusCode, &'static str, &'static str),
}
/// The plans being read right now: a page that asks twice for the same one
/// gets one reading.
static PICKS: LazyLock<flight::Group<String, Result<Outcome>>> = LazyLock::new(flight::Group::new);

/// The days of a month for something a member with Pro means to do, alone or
/// with friends.
async fn pick(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(asked): strict::Json<Asked>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    s.core.auth.scoped_quota("pick-a-day", &id, PER_MINUTE)?;
    let now = Utc::now();
    if !asked.sound(&id, now) {
        return Err(Error::Invalid);
    }
    let mut friends = asked.friends.clone();
    friends.sort();
    let key = format!(
        "{id}:{}:{}:{:?}:{}:{}:{:?}:{:?}",
        asked.year,
        asked.month,
        asked.purpose,
        asked.offset,
        friends.join(","),
        asked.latitude,
        asked.longitude
    );
    let outcome = PICKS
        .run(key, || chosen(&s, &id, asked, friends, now))
        .await?;
    Ok(match outcome {
        Outcome::Days(days) => Json(days).into_response(),
        Outcome::Refused(status, code, message) => refused(status, code, message),
    })
}

/// Reads the births, then the days on a blocking thread behind the CPU gate.
async fn chosen(
    s: &Platform,
    id: &str,
    asked: Asked,
    friends: Vec<String>,
    now: DateTime<Utc>,
) -> Result<Outcome> {
    let rows = births(s, id, &friends).await?;
    let born = |of: &str| rows.iter().find(|user| user.id() == of);
    let Some(mine) = born(id).and_then(compare::saved) else {
        return Err(Error::Invalid);
    };
    let mut people = vec![(None, mine)];
    for friend in &friends {
        let Some(theirs) = born(friend) else {
            return Ok(Outcome::Refused(
                StatusCode::FORBIDDEN,
                "SYNASTRY_NOT_GRANTED",
                "Choosing a day together needs both of you to accept comparing charts first.",
            ));
        };
        let Some(theirs) = compare::saved(theirs) else {
            return Ok(Outcome::Refused(
                StatusCode::BAD_REQUEST,
                "NO_BIRTH_DATA",
                "Each of you needs birth details saved.",
            ));
        };
        people.push((Some(friend.clone()), theirs));
    }
    let place = match (asked.latitude, asked.longitude) {
        (Some(latitude), Some(longitude)) => ((latitude, longitude), "where you are"),
        _ => ((mine.latitude, mine.longitude), "at your birthplace"),
    };
    let plea = Plea {
        purpose: asked.purpose,
        year: asked.year,
        month: asked.month,
        offset: i64::from(asked.offset) * 60_000,
        place: Some(place),
        now: now.timestamp_millis(),
    };
    let permit = s.core.cpu_permit().await.ok_or(Error::RateLimited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let people = people
            .into_iter()
            .map(|(friend, born)| {
                Ok(Chosen {
                    friend,
                    hour_known: born.hour_known,
                    chart: born.chart()?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let path = path_over(&plea)?;
        let answer = read(&path, &plea, &people)?;
        serde_json::to_value(answer)
            .map(Outcome::Days)
            .map_err(|_| Error::Unavailable)
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

/// The sky's path over the month asked about. The grid is the scorer's own
/// and is kept, so the months near today cost nothing. A month far ahead
/// asks the astronomy service for its noons once, out of the allowance of
/// pages, so it can never take the requests a trading decision needs.
fn path_over(plea: &Plea) -> Result<Path> {
    // A noon before the stretch and one after it, for the places between.
    let span = plea.span().ok_or(Error::Invalid)?;
    let from = span.0.div_euclid(DAY_MS) - 1;
    let to = span.1.div_euclid(DAY_MS) + 1;
    // The window that holds the month and lies nearest to the days the
    // scorer already keeps.
    let today = plea.now.div_euclid(DAY_MS);
    let around = today.clamp(
        to - transits::AFTER,
        (from + transits::BEFORE).max(to - transits::AFTER),
    );
    let at = DateTime::from_timestamp_millis(around * DAY_MS + DAY_MS / 2).ok_or(Error::Invalid)?;
    let window = eph::forecasting(|| transits::window(at)).map_err(|_| Error::Unavailable)?;
    Ok(Path {
        noons: window.noons().collect(),
    })
}

#[cfg(test)]
mod tests;
