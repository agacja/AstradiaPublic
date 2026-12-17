//! The Hermetic journal: the day's law from *The Kybalion* (1908), read and
//! written about, kept apart from the wellbeing check-ins so a member can use
//! either journal or both.
//!
//! The book's seven principles are paired with the seven days of the
//! planetary week: Monday the Moon and Rhythm, Tuesday Mars and Polarity,
//! Wednesday Mercury (Hermes) and Correspondence, Thursday Jupiter and
//! Mentalism, Friday Venus and Gender, Saturday Saturn and Cause and Effect,
//! Sunday the Sun and Vibration. The book gives no days: the pairing is
//! Astradia's own, and the page says so. The axioms are quoted from the book,
//! which is in the public domain. Entries are encrypted and bound to their
//! owner and day, as the check-ins are.
use super::{JournalError, Platform, Result, conflict, day, invalid, unavailable};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::get,
};
use chrono::{Datelike, Duration, NaiveDate, Utc, Weekday};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;

mod personal;
pub(in crate::platform) use personal::planet_hours;

pub(in crate::platform) const TABLE: &str = "CREATE TABLE IF NOT EXISTS hermetic_journal (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 entry_date DATE NOT NULL,
 payload BYTEA NOT NULL,
 revision VARCHAR(36) NOT NULL,
 updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (user_id, entry_date)
)";

/// Where the laws come from, said once under every day.
const SOURCE: &str = "The seven principles, their axioms and the sayings are from The Kybalion (1908) by Three Initiates, usually credited to William Walker Atkinson, now in the public domain. It is a modern book of New Thought, not one of the ancient Hermetic texts. The book gives no days and no charts. Pairing each principle with a day of the week and its planet, and reading it from your own chart, is Astradia’s own step. The planets of the days and the planetary hours are much older than the book. Astrologers have counted them since antiquity. Agrippa describes the count in his Three Books of Occult Philosophy (1533), and the Key of Solomon says what each planet’s days and hours are good for.";

/// What the page is, said once over the day.
const ABOUT: &str = "The Kybalion, a book of 1908, teaches seven laws of how the mind and the world work. Here each day of the week has its planet, and each planet has one of the laws.";

/// One of the seven Hermetic principles, as the journal shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Law {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    /// One word for the calendar.
    keyword: &'static str,
    /// The planet of its day of the week.
    pub(super) planet: &'static str,
    pub(super) day: &'static str,
    /// The book's own words.
    axiom: &'static str,
    meaning: &'static str,
    how: &'static str,
    life: &'static str,
    practice: &'static str,
    watch: &'static str,
    /// An example intention, shown in the empty field.
    intention: &'static str,
    /// The chapter of the book that teaches it.
    chapter: &'static str,
    /// The book's teaching in plain words.
    study: &'static str,
    /// The book's exercise for it, as steps.
    steps: [&'static str; 4],
    #[serde(skip)]
    pub(super) prompts: [&'static str; 6],
    #[serde(skip)]
    weekday: Weekday,
    /// The law as the law of a whole chart.
    #[serde(skip)]
    pub(super) lifelong: &'static str,
    /// The law in a part of the member, with `{area}` for the part.
    #[serde(skip)]
    pub(super) yours: &'static str,
    /// The law in a part of life named just before it.
    #[serde(skip)]
    pub(super) there: &'static str,
}

/// In the order of the book.
pub(super) static LAWS: [Law; 7] = [
    Law {
        id: "mentalism",
        name: "Mentalism",
        keyword: "Mind",
        planet: "Jupiter",
        day: "Thursday",
        weekday: Weekday::Thu,
        axiom: "The All is Mind. The Universe is Mental.",
        meaning: "Everything begins as thought. The Kybalion teaches that the whole universe is held in one great mind, so the way you hold a thing in your own mind shapes how it meets you.",
        how: "The book calls the skill mental transmutation: turning one state of mind into another, as an alchemist turns one metal into another. You do not fight a mood. You hold your mind on its better side until the mood turns. Jupiter, the planet of belief and the wider view, rules Thursday.",
        life: "Notice the story you tell about today before the day tells it to you. A plan, a worry and a hope are all thoughts first.",
        practice: "Write one sentence about something that weighs on you. Then write it again as if it had already turned out well. Read the second sentence three times today.",
        watch: "Mind is not magic. A good thought opens the door, but you still have to walk through it.",
        intention: "Today I hold in mind that I can handle what comes.",
        chapter: "The Mental Universe and Mental Transmutation",
        study: "The book teaches that everything exists in the mind of The All, as a thought exists in ours. It follows that a person can change one state of mind into another, as an alchemist changes metals, by will and attention rather than by force.",
        steps: [
            "Name the state you are in, in one word.",
            "Name the state you want instead.",
            "Hold your attention on the state you want for two minutes: remember a time you felt it, and breathe as you would in it.",
            "Each time the old state pulls you back, bring your attention gently to the new one. That is the whole art.",
        ],
        lifelong: "Your mind is your strongest tool. The life you build follows the story you hold, so guard your thoughts as you would guard your home.",
        yours: "How you hold {area} in mind shapes it today.",
        there: "Picture it there as you want it, before you act.",
        prompts: [
            "What did I believe this morning that shaped how the day went?",
            "Which thought did I repeat most today, and is it true?",
            "If my mind were a room, what would I clear out of it tonight?",
            "What do I want to hold in mind tomorrow, in one sentence?",
            "Where did I change a mood today just by seeing it differently?",
            "What would I try if I trusted my own mind completely?",
        ],
    },
    Law {
        id: "correspondence",
        name: "Correspondence",
        keyword: "Mirror",
        planet: "Mercury",
        day: "Wednesday",
        weekday: Weekday::Wed,
        axiom: "As above, so below. As below, so above.",
        meaning: "The same laws work on every level of life: in the sky, in the body, in a home and in a mind. What happens in one place mirrors what happens in another, so a small thing you understand can explain a large thing you do not.",
        how: "The Kybalion describes three great planes, the physical, the mental and the spiritual, each repeating the others in its own key. Hermes, whom the Romans called Mercury, carries messages between them, and Wednesday is his day.",
        life: "Read your outer world as a mirror of your inner one. A cluttered desk, a tense jaw and a crowded calendar often tell the same story.",
        practice: "Put one small thing in order with your full attention: a drawer, a plant, a page. Notice what changes inside you as it changes outside.",
        watch: "A mirror is not a verdict. Read the patterns, but do not blame yourself for every outer event.",
        intention: "Today I put one small thing in order.",
        chapter: "The Planes of Correspondence",
        study: "The book describes three great planes, the physical, the mental and the spiritual, each repeating the others in its own key. Knowing one level helps you understand another, as a drop of water tells you about the sea.",
        steps: [
            "Choose a problem that keeps coming back.",
            "Find where it shows in your body, your home or your money.",
            "Find the thought or belief behind it that keeps repeating.",
            "Change the smallest of the two, and watch what happens to the other.",
        ],
        lifelong: "You read patterns others miss. What happens around you mirrors what happens inside, and you learn fastest by noticing the echoes.",
        yours: "{Area} mirrors what is going on inside you today.",
        there: "Put one thing in order there and notice what changes inside you.",
        prompts: [
            "Where did my outer world mirror my inner world today?",
            "Which small habit of mine reflects a big pattern in my life?",
            "What is my body or my home trying to tell me this week?",
            "Which relationship shows me something about myself right now?",
            "What would change above if I changed one thing below?",
            "Where do I see the same lesson coming back in a new form?",
        ],
    },
    Law {
        id: "vibration",
        name: "Vibration",
        keyword: "Energy",
        planet: "Sun",
        day: "Sunday",
        weekday: Weekday::Sun,
        axiom: "Nothing rests. Everything moves. Everything vibrates.",
        meaning: "Matter, energy, mind and spirit are one thing moving at different rates. The Kybalion says that what separates a stone from a thought is only how fast it vibrates.",
        how: "To change a state, change its rate. Music, breath, movement, sunlight and company all raise or lower the note you are living on. The Sun, the source of light and warmth, rules Sunday.",
        life: "Notice what lifts your energy and what drags it down. Rooms, people, songs and habits each have a note, and you tune yourself to them.",
        practice: "Raise your note once today on purpose: ten minutes of sunlight, a song you love, a fast walk or a call to someone who makes you laugh.",
        watch: "High energy all the time is not the goal. Every note has its place, rest included.",
        intention: "Today I spend ten minutes in the sun.",
        chapter: "Vibration",
        study: "The book says everything vibrates, from spirit at the highest rate to matter at the lowest, and that heat, light, thought and feeling are vibrations too. To change a state, it teaches, change its rate.",
        steps: [
            "Rate your energy now from one to ten.",
            "Pick one thing that lifts it: light, movement, music or a person.",
            "Do it for ten minutes.",
            "Rate your energy again and write down what changed.",
        ],
        lifelong: "Your energy sets the tone of every room. When you raise your own note, everything around you follows.",
        yours: "{Area} rises with your energy today.",
        there: "Bring more light and energy there today.",
        prompts: [
            "What raised my energy today, and what lowered it?",
            "Who or what do I feel lighter around?",
            "Which habit keeps me on a low note, and what could replace it?",
            "If my day were a piece of music, how would it sound?",
            "Where did I bring light into a room today?",
            "What do I want to feel more of this week?",
        ],
    },
    Law {
        id: "polarity",
        name: "Polarity",
        keyword: "Opposites",
        planet: "Mars",
        day: "Tuesday",
        weekday: Weekday::Tue,
        axiom: "Everything is dual. Everything has poles. Everything has its pair of opposites. Like and unlike are the same. Opposites are identical in nature, but different in degree. Extremes meet. All truths are but half-truths. All paradoxes may be reconciled.",
        meaning: "Hot and cold are one thing, temperature, at two ends of a scale. So are love and hate, and courage and fear. They are not enemies but degrees of the same thing.",
        how: "Because opposites share a scale, you can move along it. The Kybalion calls this polarization: fear can become courage and anger can become drive, by sliding along the scale instead of fighting the feeling. Mars, the planet of heat and conflict, rules Tuesday.",
        life: "When a feeling is strong, find its scale and its other end. Restlessness sits on the same line as energy, and worry on the same line as care.",
        practice: "Name one feeling you want to change and write down its opposite. Then do one small thing that belongs to the other end, and notice the shift.",
        watch: "Moving to the other pole is not pretending. Feel the feeling first, then move it.",
        intention: "Today I turn restlessness into energy.",
        chapter: "Polarity",
        study: "The book explains that opposites are one thing at different degrees, as heat and cold are, and that love and hate or courage and fear sit on one scale. Its art is polarization: moving yourself along the scale to the pole you want.",
        steps: [
            "Name the feeling you want to change.",
            "Name its opposite on the same scale.",
            "For one minute, stand, breathe and speak as if you were already nearer the other pole.",
            "Repeat whenever the old pole returns, until the new one comes easily.",
        ],
        lifelong: "You feel things strongly, at both ends of the scale. Your gift is to turn heat into drive and fear into courage.",
        yours: "{Area} swings between two poles today, and you can choose the better one.",
        there: "Notice which pole you are at there, and take one step towards the other.",
        prompts: [
            "What strong feeling did I have today, and what is its other end?",
            "Where did I turn something heavy into something useful?",
            "Which conflict in my life is really two sides of one thing?",
            "What fear could become courage if I took one step?",
            "Where am I stuck at one extreme, and what lies in the middle?",
            "What was my anger or frustration trying to protect today?",
        ],
    },
    Law {
        id: "rhythm",
        name: "Rhythm",
        keyword: "Tides",
        planet: "Moon",
        day: "Monday",
        weekday: Weekday::Mon,
        axiom: "Everything flows, out and in. Everything has its tides. All things rise and fall. The pendulum-swing manifests in everything. The measure of the swing to the right is the measure of the swing to the left. Rhythm compensates.",
        meaning: "Life moves like a pendulum: work and rest, growth and decline, joy and sadness. A swing far one way is followed by a swing back.",
        how: "The Kybalion teaches the law of neutralization. You cannot stop the pendulum, but you can refuse to swing all the way with it. Hold your centre and the backward swing passes under you. The Moon, which moves the tides and changes every night, rules Monday.",
        life: "Notice where you are in your own tides this week. A low day after a high one is rhythm, not failure.",
        practice: "When the day swings low, name it: this is the back swing. Then do the next small, ordinary thing without judging the mood.",
        watch: "Rhythm is not a reason to stay down. The tide turns sooner when you keep moving.",
        intention: "Today I let the low swing pass without judging it.",
        chapter: "Rhythm",
        study: "The book describes the swing of the pendulum in everything: tides, seasons and moods. It teaches the law of neutralization: rise above the swing in your mind, and the backward swing passes beneath you instead of carrying you with it.",
        steps: [
            "Notice where you are in your swing: rising, high, falling or low.",
            "When a low comes, name it: this is the back swing.",
            "Hold your attention on the steady part of you that watches.",
            "Do the next small thing without waiting for the mood to change.",
        ],
        lifelong: "You live in tides. Trusting your highs and lows, instead of fighting them, is your way to steady strength.",
        yours: "{Area} moves in a tide today, out and back again.",
        there: "Let any low swing there pass without judging it.",
        prompts: [
            "Where am I in my own tide this week: rising, high, falling or low?",
            "What swung far one way lately, and what came back?",
            "How did I keep my centre today when things moved around me?",
            "Which rhythm in my life do I fight, and which do I trust?",
            "What does my energy look like across a month?",
            "What can I prepare now for the next high tide?",
        ],
    },
    Law {
        id: "cause",
        name: "Cause and Effect",
        keyword: "Consequence",
        planet: "Saturn",
        day: "Saturday",
        weekday: Weekday::Sat,
        axiom: "Every cause has its effect. Every effect has its cause. Everything happens according to law. Chance is but a name for law not recognized. There are many planes of causation, but nothing escapes the law.",
        meaning: "Nothing happens by chance. Every result has causes, many of them small and repeated, and every action starts a chain of results.",
        how: "The Kybalion says most people are moved by other people’s wills, by moods and by circumstance. The wise rise above that and become causes instead of effects. Saturn, the planet of time, structure and consequences, rules Saturday.",
        life: "Take one result in your life and trace it back to its causes. Then choose one cause you can set in motion today.",
        practice: "Do one small thing your future self will thank you for: a sum saved, a task finished, a kind word, an early night.",
        watch: "Seeing causes is not blaming yourself. Some causes are not yours. Work on the ones that are.",
        intention: "Today I set one good cause in motion.",
        chapter: "Causation",
        study: "The book says nothing happens by chance: chance is only law we do not see. Most people are carried along by habit, suggestion and the wills of others. The wise rise above that and become causes themselves.",
        steps: [
            "Write down one result in your life you do not like.",
            "List three causes behind it, small ones included.",
            "Pick the one cause that is yours to change.",
            "Do one thing about it today, and note it here.",
        ],
        lifelong: "You build things that last. Every choice you make is a cause, and patience turns your causes into results.",
        yours: "What you do about {area} today has lasting effects.",
        there: "Set one good cause in motion there today.",
        prompts: [
            "Which result in my life today can I trace back to a choice I made?",
            "Where was I moved by someone else’s mood or plan today?",
            "What cause do I want to set in motion this week?",
            "Which small habit, repeated, is shaping my future most?",
            "What would I do today if I believed nothing is chance?",
            "Which consequence do I keep meeting, and what causes it?",
        ],
    },
    Law {
        id: "gender",
        name: "Gender",
        keyword: "Balance",
        planet: "Venus",
        day: "Friday",
        weekday: Weekday::Fri,
        axiom: "Gender is in everything. Everything has its masculine and feminine principles. Gender manifests on all planes.",
        meaning: "Here gender is not about sex. It means two creative forces in everything: the active one that starts things, and the receptive one that holds and grows them. Nothing is created without both.",
        how: "In the mind the Kybalion calls them the I and the Me: the will that directs, and the part that receives and imagines. A balanced person can act and can receive. Venus, the planet of attraction and creation, rules Friday.",
        life: "Notice which force leads you today. Pushing too hard and waiting too long are both a loss of balance.",
        practice: "Do one thing that asks you to act and one that asks you to receive: speak up once, and once let someone help you or give to you.",
        watch: "Neither force is better. A seed has to be planted, and it needs the soil to hold it.",
        intention: "Today I act once and receive once.",
        chapter: "Gender and Mental Gender",
        study: "The book names the two creative forces masculine and feminine, and finds them in the mind as the I and the Me: the will that directs, and the part that receives, imagines and creates. A balanced mind uses both.",
        steps: [
            "Sit quietly and notice the Me: your moods, thoughts and impressions.",
            "Now notice the I: the one who watches them and can choose.",
            "From the I, choose one thought to plant for the day.",
            "Let the Me carry it: picture it and feel it, then let it grow without forcing.",
        ],
        lifelong: "You create through balance. Your best work comes when you act and receive in turn, pushing and waiting at the right times.",
        yours: "{Area} needs both action and patience today.",
        there: "Act once and receive once there today.",
        prompts: [
            "Where did I act today, and where did I receive?",
            "Which force do I lean on too much, and which do I avoid?",
            "Which idea of mine needs action, and which needs time to grow?",
            "Who helped me create something today?",
            "What would balance look like in my relationships this week?",
            "What am I ready to receive that I have been pushing away?",
        ],
    },
];

/// The book's own sayings, one a day in turn, with their chapters. Quoted from
/// the 1908 text (checked against the first edition's scan on Wikisource,
/// December 2026), whole sentences only, with its semicolons and dashes set as
/// full stops and commas. The seven axioms above are quoted whole in the same way.
const SAYINGS: [(&str, &str); 17] = [
    (
        "The lips of wisdom are closed, except to the ears of Understanding.",
        "The Hermetic Philosophy",
    ),
    (
        "When the ears of the student are ready to hear, then cometh the lips to fill them with Wisdom.",
        "The Hermetic Philosophy",
    ),
    (
        "Where fall the footsteps of the Master, the ears of those ready for his Teaching open wide.",
        "The Hermetic Philosophy",
    ),
    (
        "The Principles of Truth are Seven. He who knows these, understandingly, possesses the Magic Key before whose touch all the Doors of the Temple fly open.",
        "The Seven Hermetic Principles",
    ),
    (
        "Mind (as well as metals and elements) may be transmuted, from state to state, degree to degree, condition to condition, pole to pole, vibration to vibration.",
        "Mental Transmutation",
    ),
    (
        "True Hermetic Transmutation is a Mental Art.",
        "Mental Transmutation",
    ),
    (
        "Under, and back of, the Universe of Time, Space and Change, is ever to be found The Substantial Reality, the Fundamental Truth.",
        "The All",
    ),
    (
        "The Universe is Mental, held in the Mind of The All.",
        "The Mental Universe",
    ),
    (
        "The truly wise, knowing the nature of the Universe, use Law against laws, the higher against the lower, and by the Art of Alchemy transmute that which is undesirable into that which is worthy, and thus triumph.",
        "The Divine Paradox",
    ),
    (
        "While All is in The All, it is equally true that The All is in All. To him who truly understands this truth hath come great knowledge.",
        "The All in All",
    ),
    (
        "Knowledge, like Wealth, is intended for Use.",
        "Hermetic Axioms",
    ),
    (
        "To change your mood or mental state, change your vibration.",
        "Hermetic Axioms",
    ),
    (
        "Kill out the undesirable by changing its polarity.",
        "Hermetic Axioms",
    ),
    (
        "Rhythm may be neutralized by an application of the Art of Polarization.",
        "Hermetic Axioms",
    ),
    (
        "Nothing escapes the Principle of Cause and Effect, but there are many Planes of Causation, and one may use the laws of the higher to overcome the laws of the lower.",
        "Hermetic Axioms",
    ),
    (
        "The wise ones serve on the higher, but rule on the lower.",
        "Hermetic Axioms",
    ),
    (
        "As above, so below. As below, so above.",
        "The Planes of Correspondence",
    ),
];

#[derive(Serialize)]
pub(super) struct Saying {
    text: &'static str,
    chapter: &'static str,
}
/// The saying of a day: each in turn, a different one every day.
fn saying_of(date: NaiveDate) -> Saying {
    let (text, chapter) =
        SAYINGS[date.num_days_from_ce().rem_euclid(SAYINGS.len() as i32) as usize];
    Saying { text, chapter }
}

/// The law of a day: the principle paired with its day of the week.
pub(super) fn law_of(date: NaiveDate) -> &'static Law {
    let weekday = date.weekday();
    LAWS.iter()
        .find(|law| law.weekday == weekday)
        .unwrap_or(&LAWS[0])
}

/// Three of the law's six prompts, turning each week so the same day of the
/// week does not ask the same questions twice running.
fn prompts_of(date: NaiveDate) -> [&'static str; 3] {
    let law = law_of(date);
    let weeks = date.num_days_from_ce().div_euclid(7) as usize;
    let start = weeks % 2 * 3;
    [
        law.prompts[start],
        law.prompts[start + 1],
        law.prompts[start + 2],
    ]
}

/// A day of the week with its planet and its law, for the table of the week.
#[derive(Serialize)]
pub(super) struct WeekLaw {
    day: &'static str,
    planet: &'static str,
    law: &'static str,
    name: &'static str,
    keyword: &'static str,
}
/// The seven laws in the order of the week, Monday first.
pub(super) fn week() -> Vec<WeekLaw> {
    let mut laws: Vec<&Law> = LAWS.iter().collect();
    laws.sort_by_key(|law| law.weekday.num_days_from_monday());
    laws.into_iter()
        .map(|law| WeekLaw {
            day: law.day,
            planet: law.planet,
            law: law.id,
            name: law.name,
            keyword: law.keyword,
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Day {
    date: String,
    law: &'static Law,
    prompts: [&'static str; 3],
    saying: Saying,
    source: &'static str,
    /// What the page is, and the law of every day of the week.
    about: &'static str,
    week: Vec<WeekLaw>,
}
pub(super) fn day_of(date: NaiveDate) -> Day {
    Day {
        date: date.to_string(),
        law: law_of(date),
        prompts: prompts_of(date),
        saying: saying_of(date),
        source: SOURCE,
        about: ABOUT,
        week: week(),
    }
}

// ── The entries ─────────────────────────────────────────────────────────────

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Entry {
    pub(super) date: String,
    time_zone: String,
    /// The day's law, which must be the one the server gives that date.
    pub(super) law: String,
    intention: String,
    notes: String,
    /// The prompt written to, if any.
    prompt: String,
    /// Whether the day's practice was done.
    pub(super) practiced: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    pub(super) owner: String,
    pub(super) entry: Entry,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    entry: Entry,
    revision: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    revision: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Month {
    month: String,
}

pub(super) fn validate(entry: &Entry) -> Result<NaiveDate> {
    let date = day(&entry.date)?;
    if date > Utc::now().date_naive() + Duration::days(1)
        || entry.law != law_of(date).id
        || entry.time_zone.is_empty()
        || entry.time_zone.len() > 100
        || entry.intention.chars().count() > 300
        || entry.notes.chars().count() > 5000
        || entry.prompt.chars().count() > 500
        || (entry.intention.trim().is_empty() && entry.notes.trim().is_empty() && !entry.practiced)
    {
        return Err(invalid());
    }
    Ok(date)
}

pub(super) fn router() -> Router<Platform> {
    Router::new()
        .route("/api/wellbeing/hermetic/entries", get(list))
        .route(
            "/api/wellbeing/hermetic/entries/{date}",
            axum::routing::put(save).delete(remove),
        )
        .route(
            "/api/wellbeing/hermetic/days/{date}",
            get(day_reading).post(personal::day),
        )
        .route("/api/wellbeing/hermetic/insights", get(personal::insights))
}

pub(super) fn open(s: &Platform, owner: &str, row: &sqlx::postgres::PgRow) -> Result<Value> {
    let payload: Vec<u8> = row.try_get("payload")?;
    let plain = s.vault.decrypt(&payload).map_err(|_| unavailable())?;
    let envelope: Envelope =
        serde_json::from_str(plain.expose_secret()).map_err(|_| unavailable())?;
    let date: NaiveDate = row.try_get("entry_date")?;
    // Bind encrypted content to its account and day, in addition to query scoping.
    if envelope.owner != owner || envelope.entry.date != date.to_string() {
        return Err(unavailable());
    }
    Ok(json!({
        "entry": envelope.entry,
        "revision": row.try_get::<String, _>("revision")?,
        "updatedAt": row.try_get::<chrono::DateTime<Utc>, _>("updated_at")?,
    }))
}

/// The day's law with its prompts. It reads nothing stored, so it costs no
/// database work, but it belongs to the journal and opens with it.
async fn day_reading(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let date = day(&date)?;
    Ok(Json(json!({"success": true, "day": day_of(date)})))
}

/// A month of entries, with the law of every day of the month for the calendar.
async fn list(
    State(s): State<Platform>,
    h: HeaderMap,
    Query(q): Query<Month>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let first = day(&format!("{}-01", q.month))?;
    let rows = sqlx::query("SELECT entry_date,payload,revision,updated_at FROM hermetic_journal WHERE user_id=$1 AND entry_date >= $2 AND entry_date < $2 + interval '1 month' ORDER BY entry_date DESC")
        .bind(&owner).bind(first).fetch_all(&s.db.pool).await?;
    let entries = rows
        .iter()
        .map(|row| open(&s, &owner, row))
        .collect::<Result<Vec<_>>>()?;
    let days: Vec<Value> = first
        .iter_days()
        .take_while(|d| d.month() == first.month())
        .map(|d| {
            let law = law_of(d);
            json!({"date": d.to_string(), "law": law.id, "name": law.name, "keyword": law.keyword, "planet": law.planet})
        })
        .collect();
    Ok(Json(
        json!({"success": true, "entries": entries, "days": days, "week": week()}),
    ))
}

async fn save(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
    Json(body): Json<Save>,
) -> Result<Json<Value>> {
    s.require_subscription(&h).await?;
    let owner = s.user_id(&h)?;
    let parsed = validate(&body.entry)?;
    if body.entry.date != date
        || body
            .revision
            .as_ref()
            .is_some_and(|r| uuid::Uuid::parse_str(r).is_err())
    {
        return Err(invalid());
    }
    let text = serde_json::to_string(&Envelope {
        owner: owner.clone(),
        entry: body.entry,
    })
    .map_err(|_| invalid())?;
    let cipher = s.vault.encrypt(&text.into()).map_err(|_| unavailable())?;
    let revision = uuid::Uuid::new_v4().to_string();
    let row = if let Some(previous) = body.revision {
        sqlx::query("UPDATE hermetic_journal SET payload=$3,revision=$4,updated_at=now() WHERE user_id=$1 AND entry_date=$2 AND revision=$5 RETURNING entry_date,payload,revision,updated_at")
            .bind(&owner).bind(parsed).bind(cipher).bind(revision).bind(previous).fetch_optional(&s.db.pool).await?
    } else {
        sqlx::query("INSERT INTO hermetic_journal(user_id,entry_date,payload,revision) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING RETURNING entry_date,payload,revision,updated_at")
            .bind(&owner).bind(parsed).bind(cipher).bind(revision).fetch_optional(&s.db.pool).await?
    }.ok_or_else(conflict)?;
    Ok(Json(
        json!({"success": true, "saved": open(&s, &owner, &row)?}),
    ))
}

async fn remove(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(date): Path<String>,
    Json(body): Json<Delete>,
) -> Result<Json<Value>> {
    let owner = s.user_id(&h)?;
    let parsed = day(&date)?;
    if uuid::Uuid::parse_str(&body.revision).is_err() {
        return Err(invalid());
    }
    let result = sqlx::query(
        "DELETE FROM hermetic_journal WHERE user_id=$1 AND entry_date=$2 AND revision=$3",
    )
    .bind(owner)
    .bind(parsed)
    .bind(body.revision)
    .execute(&s.db.pool)
    .await?;
    if result.rows_affected() != 1 {
        return Err(conflict());
    }
    Ok(Json(json!({"success": true})))
}

/// Every Hermetic entry of the member, for the journal's export, which stays
/// open after a subscription ends.
pub(super) async fn export(
    s: &Platform,
    owner: &str,
) -> std::result::Result<Vec<Value>, JournalError> {
    let rows = sqlx::query("SELECT entry_date,payload,revision,updated_at FROM hermetic_journal WHERE user_id=$1 ORDER BY entry_date DESC")
        .bind(owner).fetch_all(&s.db.pool).await?;
    rows.iter().map(|row| open(s, owner, row)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_of_the_week_has_its_own_law() {
        // 2026-11-30 is a Monday.
        let monday = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let week: Vec<&str> = (0..7)
            .map(|i| law_of(monday + Duration::days(i)).id)
            .collect();
        assert_eq!(
            week,
            [
                "rhythm",
                "polarity",
                "correspondence",
                "mentalism",
                "gender",
                "cause",
                "vibration"
            ]
        );
        let mut ids: Vec<&str> = LAWS.iter().map(|l| l.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 7);
    }

    #[test]
    fn the_prompts_turn_each_week() {
        let thursday = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let next = thursday + Duration::days(7);
        assert_eq!(law_of(thursday).id, "mentalism");
        assert_ne!(prompts_of(thursday), prompts_of(next));
        assert_eq!(prompts_of(thursday), prompts_of(next + Duration::days(7)));
        let all = law_of(thursday).prompts;
        for p in prompts_of(thursday).into_iter().chain(prompts_of(next)) {
            assert!(all.contains(&p));
        }
    }

    #[test]
    fn every_text_is_plain() {
        let mut texts = vec![SOURCE, ABOUT];
        for law in &LAWS {
            texts.extend([
                law.name,
                law.keyword,
                law.planet,
                law.day,
                law.axiom,
                law.meaning,
                law.how,
                law.life,
                law.practice,
                law.watch,
                law.intention,
                law.chapter,
                law.study,
            ]);
            texts.extend(law.prompts);
            texts.extend(law.steps);
        }
        for (text, chapter) in SAYINGS {
            texts.extend([text, chapter]);
        }
        for text in texts {
            for banned in ['—', '–', '!', ';'] {
                assert!(!text.contains(banned), "{banned} in {text}");
            }
            assert!(!text.contains("  ") && text.trim() == text, "{text}");
        }
        for law in &LAWS {
            for p in law.prompts {
                assert!(p.ends_with('?'), "{p}");
            }
            assert!(
                law.how.contains(law.planet) && law.how.contains(law.day),
                "{}",
                law.id
            );
        }
    }

    fn entry(date: &str, law: &str) -> Entry {
        Entry {
            date: date.into(),
            time_zone: "Europe/Warsaw".into(),
            law: law.into(),
            intention: "Today I set one good cause in motion.".into(),
            notes: String::new(),
            prompt: String::new(),
            practiced: false,
        }
    }

    #[test]
    fn an_entry_must_carry_its_days_law_and_say_something() {
        assert!(validate(&entry("2026-11-28", "cause")).is_ok());
        assert!(validate(&entry("2026-11-28", "rhythm")).is_err());
        let mut empty = entry("2026-11-28", "cause");
        empty.intention = " ".into();
        assert!(validate(&empty).is_err());
        empty.practiced = true;
        assert!(validate(&empty).is_ok());
        let mut long = entry("2026-11-28", "cause");
        long.notes = "x".repeat(5001);
        assert!(validate(&long).is_err());
        assert!(
            validate(&entry(
                "2099-01-01",
                law_of(NaiveDate::from_ymd_opt(2099, 1, 1).unwrap()).id
            ))
            .is_err()
        );
    }

    #[test]
    fn a_day_carries_its_law_prompts_and_source() {
        let value =
            serde_json::to_value(day_of(NaiveDate::from_ymd_opt(2026, 12, 2).unwrap())).unwrap();
        assert_eq!(value["law"]["id"], "correspondence");
        assert_eq!(value["law"]["planet"], "Mercury");
        assert_eq!(value["prompts"].as_array().unwrap().len(), 3);
        assert!(value["law"].get("prompts").is_none() && value["law"].get("weekday").is_none());
        assert!(value["source"].as_str().unwrap().contains("Kybalion"));
        assert_eq!(value["law"]["steps"].as_array().unwrap().len(), 4);
        // The table of the week, Monday first, says why the day has its law.
        assert!(
            value["about"]
                .as_str()
                .unwrap()
                .contains("each day of the week")
        );
        let week = value["week"].as_array().unwrap();
        let days: Vec<&str> = week.iter().map(|d| d["day"].as_str().unwrap()).collect();
        assert_eq!(
            days,
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday"
            ]
        );
        assert_eq!(week[2]["law"], value["law"]["id"]);
        assert_eq!(week[2]["planet"], "Mercury");
        assert_eq!(week[0]["name"], "Rhythm");
        assert_eq!(week[0]["keyword"], "Tides");
        assert!(!value["saying"]["text"].as_str().unwrap().is_empty());
        // A different saying every day, all of them in turn.
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let texts: std::collections::BTreeSet<&str> = (0..SAYINGS.len() as i64)
            .map(|i| saying_of(start + Duration::days(i)).text)
            .collect();
        assert_eq!(texts.len(), SAYINGS.len());
    }
}
