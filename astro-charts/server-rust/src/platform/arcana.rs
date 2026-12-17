//! Arcana Journey: a short adventure of tactical fights, played with one
//! tarot character for life under the member's own transits.
//!
//! The service is the only place the game is played. The app sends one move
//! and draws the answer: it never sends HP, XP, a card's effect or an
//! outcome, and the bodies below have no field for any of them. The rules are
//! in `rules.rs` (a fight), `road.rs` (an adventure), `foes.rs` and
//! `roster.rs`; `sky.rs` turns the member's transits into at most three
//! conditions of play; `store.rs` keeps it all; `view.rs` is what the app is
//! shown. Nothing here is drawn by a language model, and no rule reads a
//! clock, so a saved adventure goes on exactly as it was left.
//!
//! The game is free: any account can play.
use super::{Error, Platform, refused};
use crate::security::strict;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

mod campaigns;
mod companions;
mod equipment;
mod foes;
mod gifts;
mod progression;
mod road;
mod roster;
mod rules;
mod sanctum;
mod sky;
mod store;
mod tarot;
mod tree;
mod trials;
mod view;

pub(in crate::platform) use sanctum::SANCTUM_TABLE;
pub(in crate::platform) use store::{CAMPAIGN_TABLE, EQUIPMENT_TABLE, LOADOUT_COLUMN, TABLES};

use campaigns::JourneyPath;
use equipment::Tactic;
use road::{Kind, Opponent, Run, Step};
use rules::{Card, Charm, Kit, Sixth, Third};
use store::{Loaded, Saved};

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/arcana", get(home))
        .route("/api/arcana/begin", post(begin))
        .route("/api/arcana/adventures", post(start))
        .route("/api/arcana/duels", post(duel))
        .route("/api/arcana/friends", get(friends))
        .route("/api/arcana/talents", post(talent))
        .route("/api/arcana/loadout", post(loadout))
        .route(
            "/api/arcana/sanctum",
            get(sanctum::read)
                .post(sanctum::save)
                .layer(axum::extract::DefaultBodyLimit::max(32 * 1024)),
        )
        .route("/api/arcana/runs/{kind}/act", post(act))
        .route("/api/arcana/runs/{kind}/abandon", post(abandon))
}

/// A refusal: the service's usual one, or one of the game's own with a code
/// the app knows and, where it helps, the run as it stands.
struct No(Box<Response>);
impl IntoResponse for No {
    fn into_response(self) -> Response {
        *self.0
    }
}
impl From<Error> for No {
    fn from(error: Error) -> Self {
        Self(Box::new(error.into_response()))
    }
}
impl From<sqlx::Error> for No {
    fn from(error: sqlx::Error) -> Self {
        Error::from(error).into()
    }
}
type Answer = std::result::Result<Json<Value>, No>;

fn no(status: StatusCode, code: &str, message: &str) -> No {
    No(Box::new(refused(status, code, message)))
}
/// A refusal that carries the run as it stands, so the app can show it
/// without asking again.
fn no_with(code: &str, message: &str, run: Value) -> No {
    No(Box::new(
        (
            StatusCode::CONFLICT,
            Json(json!({"success": false, "code": code, "error": message, "run": run})),
        )
            .into_response(),
    ))
}
fn shown(saved: &Saved) -> Value {
    view::run(&saved.run, &saved.id, saved.revision)
}

const NOT_BEGUN: (&str, &str) = ("NOT_BEGUN", "Meet your character first.");
fn not_begun() -> No {
    no(StatusCode::CONFLICT, NOT_BEGUN.0, NOT_BEGUN.1)
}

/// What the game is, said before it is begun.
const ABOUT: [&str; 3] = [
    "One of the 22 Major Arcana becomes your character. It is drawn once, by chance, and it stays yours.",
    "Each day your own transits change the conditions you play under. The game reads them from the birth details you confirm here, and keeps those for good.",
    "The transits are real. What they do in a fight is a rule of this game, not a reading of your day.",
];

async fn home(State(s): State<Platform>, h: HeaderMap) -> Answer {
    let user = s.user_id(&h)?;
    let now = Utc::now();
    let today = now.date_naive();
    let Some(home) = store::home(&s, &user, today).await? else {
        // Not begun: the birth details the account holds, to be confirmed.
        let account = s.db.user(&user).await?.ok_or(Error::Unauthorized)?;
        return Ok(Json(json!({
            "success": true,
            "rules": rules::RULES,
            "character": null,
            "birth": sky::Birth::of(&account, now).map(|birth| birth.view()),
            "about": ABOUT,
        })));
    };
    let profile = &home.profile;
    let sky = store::sky(&s, &user, profile, now).await;
    let mut runs = json!({});
    for saved in home.runs.iter().filter(|saved| saved.run.outcome.is_none()) {
        runs[saved.kind.name()] = shown(saved);
    }
    Ok(Json(json!({
        "success": true,
        "rules": rules::RULES,
        "character": view::character(&profile.shown()),
        "birth": profile.birth.view(),
        "sky": sky.as_ref().map(|(sky, stale)| sky::view(&sky.clone().upgrade(), *stale)),
        "realm": view::realm(profile.chapter),
        "campaigns":store::campaign_view(&home),
        "runs": runs,
        "retired": home.retired.iter().map(|kind| kind.name()).collect::<Vec<_>>(),
        "gate": {
            "day": today.to_string(),
            "open": profile.chapter >= GATE_OPENS,
            "opensAfter": road::STORY[usize::from(GATE_OPENS - 2)].title,
            "best": home.trial.map(|trial| trial.0),
            "cleared": home.trial.is_some_and(|trial| trial.1),
            "xp": road::GATE_XP,
        },
        "duelVision":daily_vision(today),
        "duels": {"open": profile.trained, "xp": road::DUEL_XP, "rounds": rules::DUEL_ROUNDS},
        "codex": view::codex(&profile.met),
        "progression": progression::view(profile, home.runs.iter().any(|saved| saved.kind == Kind::Journey && saved.run.outcome.is_none())),
    })))
}
/// The Daily Gate opens once this chapter is open: after the first is done.
const GATE_OPENS: u8 = 2;

/// The birth details the member saw and confirmed. They must be the ones the
/// account holds now: what is sealed is what was read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Begin {
    date: String,
    time: Option<String>,
}
async fn begin(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Begin>,
) -> Answer {
    let user = s.user_id(&h)?;
    let account = s.db.user(&user).await?.ok_or(Error::Unauthorized)?;
    let Some(birth) = sky::Birth::of(&account, Utc::now()) else {
        return Err(no(
            StatusCode::CONFLICT,
            "BIRTH_REQUIRED",
            "Add your date and place of birth to your profile first.",
        ));
    };
    if birth.date != b.date || birth.time != b.time.filter(|time| !time.is_empty()) {
        return Err(no(
            StatusCode::CONFLICT,
            "BIRTH_CHANGED",
            "Your birth details have changed. Check them again.",
        ));
    }
    let avatar = store::begin(&s, &user, &birth).await?;
    Ok(Json(json!({
        "success": true,
        "character": view::character(&view::Shown {
            avatar,
            xp: 0,
            third: None,
            sixth: None,
            trained: false,
            runs: 0,
            wins: 0,
        }),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    kind: String,
    chapter: Option<u8>,
    experience: Option<Experience>,
    #[serde(rename = "journeyPath")]
    journey_path: Option<JourneyPath>,
    vision: Option<String>,
    #[serde(rename = "lightEnvironment")]
    light_environment: Option<String>,
    #[serde(rename = "appTransaction")]
    app_transaction: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum Experience {
    #[serde(rename = "livingJourney")]
    LivingJourney,
    #[serde(rename = "tarotJourneys")]
    TarotJourneys,
}
/// An unfinished run of a kind stands until it is finished or left.
fn active(home: &store::Home, kind: Kind) -> std::result::Result<Option<String>, No> {
    match home.runs.iter().find(|saved| saved.kind == kind) {
        Some(saved) if saved.run.outcome.is_none() => Err(no_with(
            "RUN_ACTIVE",
            "You have one in progress.",
            shown(saved),
        )),
        Some(saved) => Ok(Some(saved.id.clone())),
        None => Ok(None),
    }
}
async fn keep_new(
    s: &Platform,
    user: &str,
    kind: Kind,
    run: &Run,
    replaces: Option<&str>,
) -> Answer {
    let id = uuid::Uuid::new_v4().to_string();
    let Some(run) = store::start(s, user, kind, &id, run, replaces).await? else {
        // Another request began one a moment ago.
        return Err(no(
            StatusCode::CONFLICT,
            "RUN_ACTIVE",
            "You have one in progress.",
        ));
    };
    Ok(Json(
        json!({"success": true, "run": view::run(&run, &id, 0)}),
    ))
}
fn sky_unavailable() -> No {
    no(
        StatusCode::SERVICE_UNAVAILABLE,
        "SKY_UNAVAILABLE",
        "Your transits could not be read just now. Try again in a moment.",
    )
}

/// Older clients can still start a road on the version they understand.
/// A pre-upgrade server ignores this query and keeps serving its original road.
#[derive(Deserialize)]
struct JourneyFeatures {
    moonwater: Option<bool>,
    starlit: Option<bool>,
    mirror: Option<bool>,
    visions: Option<bool>,
}

fn daily_vision(day: chrono::NaiveDate) -> &'static str {
    let ids = [
        "wolf",
        "moth",
        "garden",
        "chains",
        "reflection",
        "flame",
        "crown",
        "storm",
    ];
    ids[store::day_number(day).rem_euclid(8) as usize]
}

/// Decide once before keeping the run. Only wallet results on this account
/// can back an equipped power. The preferences backup cannot grant powers.
/// A missing proof, empty wallet or offline StoreKit still leaves a free
/// shared daily loan, and the same loan is available to every duelist.
async fn journey_seal(
    s: &Platform,
    user: &str,
    start: &Start,
    now: chrono::DateTime<Utc>,
) -> Result<(String, &'static str), Error> {
    let loan = || (daily_vision(now.date_naive()).to_owned(), "loan");
    let environment = match start.light_environment.as_deref() {
        Some("Production") => "Production",
        Some("Sandbox")
            if start
                .app_transaction
                .as_deref()
                .is_some_and(|jws| super::apple::sandbox_app(jws, now)) =>
        {
            "Sandbox"
        }
        _ => return Ok(loan()),
    };
    let wallet: Option<(Vec<String>, Option<String>)> =
        sqlx::query_as("SELECT visions,last FROM arcana_light WHERE user_id=$1 AND environment=$2")
            .bind(user)
            .bind(environment)
            .fetch_optional(&s.db.pool)
            .await?;
    let Some((owned, last)) = wallet else {
        return Ok(loan());
    };
    if let Some(id) = &start.vision
        && sanctum::relic(id)
        && owned.contains(id)
    {
        return Ok((id.clone(), "equipped"));
    }
    Ok(match last {
        Some(id) if sanctum::relic(&id) && owned.contains(&id) => (id, "last"),
        _ => loan(),
    })
}

async fn start(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Query(features): strict::Query<JourneyFeatures>,
    strict::Json(b): strict::Json<Start>,
) -> Answer {
    let user = s.user_id(&h)?;
    let kind = Kind::named(&b.kind)
        .filter(|kind| *kind != Kind::Duel)
        .ok_or(Error::Invalid)?;
    if (b.chapter.is_some() || b.experience.is_some() || b.journey_path.is_some())
        && kind != Kind::Journey
    {
        return Err(Error::Invalid.into());
    }
    let seal_requested = b.vision.is_some()
        || b.light_environment.is_some()
        || b.app_transaction.is_some()
        || features.visions == Some(true);
    if seal_requested
        && (kind != Kind::Journey
            || features.starlit != Some(true)
            || b.experience != Some(Experience::TarotJourneys))
    {
        return Err(Error::Invalid.into());
    }
    if b.journey_path.is_some() && b.experience != Some(Experience::TarotJourneys) {
        return Err(Error::Invalid.into());
    }
    let journey_path = b.journey_path.unwrap_or_default();
    let now = Utc::now();
    let today = now.date_naive();
    let home = store::home(&s, &user, today).await?.ok_or_else(not_begun)?;
    let replaces = active(&home, kind)?;
    let profile = &home.profile;
    let run = match kind {
        Kind::Training => Run::training(profile.avatar),
        Kind::Journey => {
            if !profile.trained {
                return Err(no(
                    StatusCode::CONFLICT,
                    "TRAIN_FIRST",
                    "Finish the first lesson before you set out.",
                ));
            }
            let open = if b.experience == Some(Experience::TarotJourneys) {
                store::campaign_next(profile, journey_path).min(journey_path.chapter_count())
            } else {
                profile.chapter.clamp(1, road::CHAPTERS)
            };
            let chapter = b.chapter.unwrap_or(open);
            if chapter == 0 || chapter > open {
                return Err(no(
                    StatusCode::CONFLICT,
                    "CHAPTER_LOCKED",
                    "That chapter opens when the one before it is done.",
                ));
            }
            let (mut sky, stale) = store::sky(&s, &user, profile, now)
                .await
                .ok_or_else(sky_unavailable)?;
            sky.stale = stale;
            match b.experience {
                Some(Experience::TarotJourneys) if features.starlit == Some(true) => {
                    Run::starlit_journey(
                        profile.kit(),
                        chapter,
                        sky,
                        store::seed()?,
                        journey_path,
                        &profile.met,
                    )
                }
                Some(Experience::TarotJourneys) if features.moonwater == Some(true) => {
                    Run::moon_journey(profile.kit(), chapter, sky, store::seed()?, journey_path)
                        .recall(&profile.met)
                }
                Some(Experience::TarotJourneys) => {
                    Run::mirror_journey(profile.kit(), chapter, sky, store::seed()?, journey_path)
                }
                Some(Experience::LivingJourney) => {
                    Run::living_journey(profile.kit(), chapter, sky, store::seed()?)
                }
                None => Run::journey(profile.kit(), chapter, sky, store::seed()?),
            }
        }
        Kind::Gate => {
            if profile.chapter < GATE_OPENS {
                return Err(no(
                    StatusCode::CONFLICT,
                    "GATE_LOCKED",
                    "The Daily Gate opens when the first chapter is done.",
                ));
            }
            let (mut sky, stale) = store::sky(&s, &user, profile, now)
                .await
                .ok_or_else(sky_unavailable)?;
            sky.stale = stale;
            Run::gate(profile.kit(), sky, store::day_number(today))
        }
        Kind::Duel => return Err(Error::Invalid.into()),
    };
    let mut run = if features.starlit == Some(true) {
        run.responsive()
    } else {
        run
    };
    if seal_requested {
        let (id, source) = journey_seal(&s, &user, &b, now).await?;
        run.equip_vision(&id);
        run.vision_status = Some(source.to_owned());
    }
    keep_new(&s, &user, kind, &run, replaces.as_deref()).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Challenge {
    rival: String,
}
async fn duel(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Query(features): strict::Query<JourneyFeatures>,
    strict::Json(b): strict::Json<Challenge>,
) -> Answer {
    let user = s.user_id(&h)?;
    if b.rival.is_empty() || b.rival.len() > 64 || b.rival == user {
        return Err(Error::Invalid.into());
    }
    let home = store::home(&s, &user, Utc::now().date_naive())
        .await?
        .ok_or_else(not_begun)?;
    if !home.profile.trained {
        return Err(no(
            StatusCode::CONFLICT,
            "TRAIN_FIRST",
            "Finish the first lesson before you duel.",
        ));
    }
    let replaces = active(&home, Kind::Duel)?;
    let Some(rival) = store::rival(&s, &user, &b.rival).await? else {
        return Err(no(
            StatusCode::NOT_FOUND,
            "NO_SUCH_RIVAL",
            "Only a friend who has a character can be challenged.",
        ));
    };
    let theirs = Kit {
        avatar: rival.avatar,
        third: rival.third,
        sixth: rival.sixth,
        ..Kit::default()
    };
    let run = Run::duel(
        home.profile.kit(),
        theirs,
        Opponent {
            id: rival.id,
            name: rival.name,
            avatar: rival.avatar,
            level: view::level(rival.xp).0,
        },
    );
    let mut run = match (features.starlit, features.mirror) {
        (Some(true), Some(true)) => run.shared_duel(),
        (Some(true), _) => run.responsive(),
        _ => run,
    };
    if features.visions == Some(true)
        && features.starlit == Some(true)
        && features.mirror == Some(true)
    {
        run.equip_vision(daily_vision(Utc::now().date_naive()));
        run.vision_status = Some("duel".to_owned());
    }
    keep_new(&s, &user, Kind::Duel, &run, replaces.as_deref()).await
}

async fn friends(State(s): State<Platform>, h: HeaderMap) -> Answer {
    let user = s.user_id(&h)?;
    let today = Utc::now().date_naive();
    let friends: Vec<Value> = store::friends(&s, &user, today)
        .await?
        .iter()
        .map(|friend| {
            let them = roster::of(friend.avatar);
            json!({
                "id": friend.id,
                "name": friend.name,
                "avatar": {"id": them.id, "numeral": them.numeral, "name": them.name},
                "level": view::level(friend.xp).0,
                "record": {"wins": friend.record.0, "losses": friend.record.1},
                "theirs": {"wins": friend.theirs.0, "losses": friend.theirs.1},
                "xpToday": !friend.paid,
                "gate": friend.trial.map(|(score, cleared)| json!({"score": score, "cleared": cleared})),
            })
        })
        .collect();
    Ok(Json(json!({
        "success": true,
        "day": today.to_string(),
        "friends": friends,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Talent {
    level: u8,
    choice: String,
}
async fn talent(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Talent>,
) -> Answer {
    let user = s.user_id(&h)?;
    let (third, sixth) = match (b.level, b.choice.as_str()) {
        (view::THIRD_AT, "hp") => (Some(Third::Hp), None),
        (view::THIRD_AT, "strike") => (Some(Third::Strike), None),
        (view::SIXTH_AT, "guard") => (None, Some(Sixth::Guard)),
        (view::SIXTH_AT, "ground") => (None, Some(Sixth::Ground)),
        _ => return Err(Error::Invalid.into()),
    };
    if !store::choose(&s, &user, third, sixth).await? {
        return Err(no(
            StatusCode::CONFLICT,
            "TALENT_CLOSED",
            "That talent opens at a higher level.",
        ));
    }
    Ok(Json(json!({"success": true})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Loadout {
    charms: Vec<Charm>,
    equipment: Option<equipment::Loadout>,
}

async fn loadout(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Loadout>,
) -> Answer {
    let user = s.user_id(&h)?;
    match store::equip_with_equipment(&s, &user, &b.charms, b.equipment).await? {
        store::LoadoutResult::Missing => return Err(not_begun()),
        store::LoadoutResult::Active => {
            return Err(no(
                StatusCode::CONFLICT,
                "RUN_ACTIVE",
                "Finish or leave your Journey before changing keepsakes.",
            ));
        }
        store::LoadoutResult::Refused(why) => {
            let (code, message) = match why {
                progression::Refused::Locked => (
                    "KEEPSAKE_LOCKED",
                    "That keepsake has not opened at your level.",
                ),
                progression::Refused::Slots => (
                    "LOADOUT_SLOTS",
                    "Your chosen keepsakes exceed your unlocked slots.",
                ),
                progression::Refused::Duplicate => {
                    ("LOADOUT_DUPLICATE", "Each keepsake can be equipped once.")
                }
                progression::Refused::Pillar => (
                    "LOADOUT_PILLAR",
                    "Choose at most one keepsake from each pillar.",
                ),
            };
            return Err(no(StatusCode::CONFLICT, code, message));
        }
        store::LoadoutResult::InvalidEquipment => {
            return Err(no(
                StatusCode::CONFLICT,
                "EQUIPMENT_LOCKED",
                "Choose unlocked equipment for its matching slot.",
            ));
        }
        store::LoadoutResult::Saved => {}
    }
    let home = store::home(&s, &user, Utc::now().date_naive())
        .await?
        .ok_or_else(not_begun)?;
    let active = home
        .runs
        .iter()
        .any(|saved| saved.kind == Kind::Journey && saved.run.outcome.is_none());
    Ok(Json(
        json!({"success": true, "progression": progression::view(&home.profile, active)}),
    ))
}

/// One move. Exactly one action is sent, with the revision the app
/// played it from. There is no field for what a move does.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    revision: i32,
    #[serde(rename = "runId")]
    run_id: Option<String>,
    card: Option<Card>,
    choice: Option<u8>,
    pass: Option<bool>,
    auto: Option<bool>,
    #[serde(rename = "holdSpecial")]
    hold_special: Option<bool>,
    tactic: Option<Tactic>,
    mastery: Option<Tactic>,
    weave: Option<String>,
}
impl Move {
    fn action(&self) -> Option<Act> {
        if self.mastery.is_some() || self.weave.is_some() {
            if self.run_id.as_deref().is_none_or(str::is_empty)
                || self.tactic.is_some()
                || self.choice.is_some()
                || self.card.is_some()
                || self.auto.is_some()
                || self.pass.is_some()
                || self.hold_special.is_some()
            {
                return None;
            }
            return match (self.mastery, self.weave.as_deref()) {
                (Some(spell), None) => Some(Act::Mastery(spell)),
                (None, Some(input))
                    if input.is_ascii()
                        && (1..=if input.starts_with("rites.") {
                            512
                        } else if input.starts_with("spell.") || input.starts_with("secret.") {
                            64
                        } else {
                            32
                        })
                            .contains(&input.len()) =>
                {
                    Some(Act::Weave(input.to_owned()))
                }
                _ => None,
            };
        }
        if let Some(tactic) = self.tactic {
            return (self.card.is_none()
                && self.choice.is_none()
                && self.pass.is_none()
                && self.auto.is_none()
                && self.hold_special.is_none())
            .then_some(Act::Tactic(tactic));
        }
        match (
            self.card,
            self.choice,
            self.pass,
            self.auto,
            self.hold_special,
        ) {
            (Some(card), None, None, None, None) => Some(Act::Card(card)),
            (None, Some(choice), None, None, None) => Some(Act::Choice(choice)),
            (None, None, Some(true), None, None) => Some(Act::Pass),
            (None, None, None, Some(true), None | Some(false)) => Some(Act::Auto),
            (None, None, None, Some(true), Some(true)) => Some(Act::AutoHoldingSpecial),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Leave {
    revision: i32,
    #[serde(rename = "runId")]
    run_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Act {
    Card(Card),
    Choice(u8),
    Pass,
    Leave,
    Auto,
    AutoHoldingSpecial,
    Tactic(Tactic),
    Mastery(Tactic),
    Weave(String),
}
impl Act {
    /// The move as it is kept beside the revision it made.
    fn bytes(&self) -> Vec<u8> {
        match *self {
            Act::Card(card) => [0, card as u8],
            Act::Choice(choice) => [1, choice],
            Act::Pass => [2, 0],
            Act::Leave => [3, 0],
            Act::Auto => [4, 0],
            Act::AutoHoldingSpecial => [4, 1],
            Act::Tactic(tactic) => [5, tactic as u8],
            Act::Mastery(tactic) => [6, tactic as u8],
            Act::Weave(ref trace) => return [&[7u8][..], trace.as_bytes()].concat(),
        }
        .to_vec()
    }
}

async fn act(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(kind): Path<String>,
    strict::Json(b): strict::Json<Move>,
) -> Answer {
    let user = s.user_id(&h)?;
    let kind = Kind::named(&kind).ok_or(Error::NotFound)?;
    let what = b.action().ok_or(Error::Invalid)?;
    play_expected(&s, &user, kind, b.revision, what, b.run_id.as_deref()).await
}
async fn abandon(
    State(s): State<Platform>,
    h: HeaderMap,
    Path(kind): Path<String>,
    strict::Json(b): strict::Json<Leave>,
) -> Answer {
    let user = s.user_id(&h)?;
    let kind = Kind::named(&kind).ok_or(Error::NotFound)?;
    play_expected(&s, &user, kind, b.revision, Act::Leave, b.run_id.as_deref()).await
}

const STALE: (&str, &str) = ("STALE", "This was played from an older turn.");

async fn play_expected(
    s: &Platform,
    user: &str,
    kind: Kind,
    revision: i32,
    what: Act,
    run_id: Option<&str>,
) -> Answer {
    let saved = match store::load(s, user, kind).await? {
        Some(Loaded::Run(saved)) => *saved,
        Some(Loaded::Retired) => {
            return Err(no(
                StatusCode::GONE,
                "RUN_RETIRED",
                "The rules have changed since this one began, so it was closed. What it earned is kept.",
            ));
        }
        None => {
            return Err(no(
                StatusCode::NOT_FOUND,
                "NO_RUN",
                "There is nothing in progress here.",
            ));
        }
    };
    if run_id.is_some_and(|id| id != saved.id) {
        return Err(no_with(STALE.0, STALE.1, shown(&saved)));
    }
    let last = what.bytes();
    if revision != saved.revision {
        // The same move, sent again because its answer was lost on the way:
        // it was made once, and this is how things stand.
        if revision.checked_add(1) == Some(saved.revision)
            && saved.last.as_deref() == Some(&last[..])
        {
            return Ok(Json(json!({
                "success": true,
                "replayed": true,
                "run": shown(&saved),
                "events": [],
                "rewards": [],
            })));
        }
        return Err(no_with(STALE.0, STALE.1, shown(&saved)));
    }
    let mut run = saved.run.clone();
    let moved = match what {
        Act::Card(card) => run.play(Some(card)),
        Act::Pass => run.play(None),
        Act::Choice(choice) => run.choose(choice),
        Act::Leave => run.leave().map(|()| Step::default()),
        Act::Auto => run.autoplay(),
        Act::AutoHoldingSpecial => run.autoplay_holding_special(),
        Act::Tactic(tactic) => run.tactical_turn(tactic),
        Act::Mastery(tactic) => run.master_cast(tactic),
        Act::Weave(trace) => run.interact(&trace),
    };
    let mut step = moved.map_err(|refused| {
        let (code, message) = view::refusal(refused);
        no_with(code, message, shown(&saved))
    })?;
    // A Daily Gate pays once a day, and a duel once a day for each friend.
    let ledger = store::ledger(&saved, Utc::now().date_naive());
    if !step.rewards.is_empty()
        && matches!(kind, Kind::Gate | Kind::Duel)
        && store::paid(s, user, &ledger).await?
    {
        let unpaid: u32 = step.rewards.drain(..).map(|reward| reward.xp).sum();
        run.xp = run.xp.saturating_sub(unpaid);
    }
    let Some(kept) = store::save(s, user, &saved, &run, &last, &step, &ledger).await? else {
        // Another request moved the run between this one's read and write.
        return Err(no(StatusCode::CONFLICT, STALE.0, STALE.1));
    };
    let mut answer = json!({
        "success": true,
        "run": view::run(&run, &saved.id, saved.revision + 1),
        "events": view::events(step.events),
        "rewards": step
            .rewards
            .iter()
            .map(|reward| json!({"xp": reward.xp, "why": reward.why}))
            .collect::<Vec<_>>(),
    });
    if let Some((xp, paid)) = kept.xp {
        let (level, into, next) = view::level(xp);
        answer["character"] = json!({
            "level": level,
            "xp": xp,
            "into": into,
            "next": next,
            "leveledUp": level > view::level(xp.saturating_sub(paid)).0,
            "unlocks": progression::unlocks(view::level(xp.saturating_sub(paid)).0, level),
        });
    }
    Ok(Json(answer))
}

#[cfg(test)]
mod tests;
