//! Tarot spreads: the Celtic Cross, the horseshoe, the career cross, the
//! twelve houses, the year, the elements, the chakras, the shadow, the Major
//! Arcana and the Moon's two, with what each is for and how it is read.
//!
//! The server shuffles and draws, so a spread that waits for the Moon cannot
//! be opened early, and reads the cards (`reading`). Nothing is kept: a
//! reading is answered once and forgotten. The three cards of the free Tarot
//! page are drawn and read on the page itself.
mod deck;
mod moon;
mod reading;
mod spreads;
mod words;

use super::{Error, Platform, Result, refused};
use crate::security::strict;
use argon2::password_hash::rand_core::{OsRng, RngCore};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use deck::{Drawn, MAJORS};
use moon::{Phase, Window};
use serde::{Deserialize, Serialize};
use spreads::{At, Kind, SPREADS, Spread};

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/tarot/spreads", get(list))
        .route("/api/tarot/reading", post(read))
}

#[derive(Serialize)]
struct PlaceOut {
    title: String,
    asks: String,
    #[serde(flatten)]
    at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offered {
    requires_pro: bool,
    id: &'static str,
    name: &'static str,
    short: &'static str,
    purpose: &'static str,
    when: &'static str,
    cards: usize,
    /// Whether it can be asked about one area of life.
    area: bool,
    /// "new" or "full" for a spread that waits for the Moon.
    moon: Option<&'static str>,
    /// When a spread that waits for the Moon is open.
    window: Option<Window>,
    /// The table's size, in card widths. A card is 1 wide and 5/3 high.
    width: f64,
    height: f64,
    places: Vec<PlaceOut>,
}

#[derive(Serialize)]
struct Offer {
    success: bool,
    spreads: Vec<Offered>,
}

/// The windows of the new and the full Moon at `now`.
async fn windows(now: DateTime<Utc>) -> Result<(Window, Window)> {
    tokio::task::spawn_blocking(move || moon::windows(now))
        .await
        .map_err(|_| Error::Unavailable)?
        .map_err(|_| Error::Unavailable)
}

fn window_of(spread: &Spread, (new, full): (Window, Window)) -> Option<Window> {
    spread.moon.map(|phase| match phase {
        Phase::New => new,
        Phase::Full => full,
    })
}

// Three Cards is drawn locally. The two lunar spreads keep their time windows
// for every plan. Both the catalogue and the draw check this same rule.
fn requires_pro(spread: &Spread) -> bool {
    !matches!(spread.kind, Kind::Elements | Kind::Full | Kind::New)
}

fn offer(now: DateTime<Utc>, moons: (Window, Window)) -> Offer {
    Offer {
        success: true,
        spreads: SPREADS
            .iter()
            .map(|s| Offered {
                requires_pro: requires_pro(s),
                id: s.id,
                name: s.name,
                short: s.short,
                purpose: s.purpose,
                when: s.when,
                cards: s.cards,
                area: s.area,
                moon: s.moon.map(|phase| match phase {
                    Phase::New => "new",
                    Phase::Full => "full",
                }),
                window: window_of(s, moons),
                width: s.width,
                height: s.height,
                places: s
                    .places(now)
                    .into_iter()
                    .map(|p| PlaceOut {
                        title: p.title,
                        asks: p.asks,
                        at: p.at,
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Catalogue {
    #[serde(default)]
    include_pro: bool,
}

async fn list(
    State(s): State<Platform>,
    headers: HeaderMap,
    strict::Query(query): strict::Query<Catalogue>,
) -> Result<Json<Offer>> {
    let now = Utc::now();
    let mut catalogue = offer(now, windows(now).await?);
    // New clients can preview paid layouts. Older versions can only draw a
    // listed spread, so only show those their account can open.
    if !query.include_pro && s.require_subscription(&headers).await.is_err() {
        catalogue.spreads.retain(|spread| !spread.requires_pro);
    }
    Ok(Json(catalogue))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    /// A spread's id, "celtic-cross".
    spread: String,
    /// The area of life it is about, for a spread that can be asked about one.
    area: Option<String>,
}

#[derive(Serialize)]
struct Answer {
    success: bool,
    #[serde(flatten)]
    reading: reading::Reading,
}

/// A number below `n`, each as likely: numbers that would favour the first few
/// are thrown again.
fn below(n: u32, next: &mut impl FnMut() -> Option<u32>) -> Option<u32> {
    let fair = u32::MAX - u32::MAX % n;
    loop {
        let thrown = next()?;
        if thrown < fair {
            return Some(thrown % n);
        }
    }
}

/// Shuffles the spread's deck and deals it, each card upright or reversed.
/// The Major Arcana spread deals four cards and finds the fifth.
fn deal(spread: &Spread, next: &mut impl FnMut() -> Option<u32>) -> Option<Vec<Drawn>> {
    let cards = &deck::deck().cards;
    let majors = spread.kind == Kind::Majors;
    let mut order: Vec<usize> = (0..if majors { MAJORS } else { cards.len() }).collect();
    let dealt = if majors { 4 } else { spread.cards };
    for i in 0..dealt {
        let rest = u32::try_from(order.len() - i).ok()?;
        let j = i + below(rest, next)? as usize;
        order.swap(i, j);
    }
    let mut drawn = Vec::with_capacity(spread.cards);
    for &i in &order[..dealt] {
        drawn.push(Drawn {
            card: &cards[i],
            reversed: below(2, next)? == 1,
        });
    }
    if majors {
        let (key, _) = reading::wirth([order[0], order[1], order[2], order[3]]);
        drawn.push(Drawn {
            card: &cards[key],
            reversed: false,
        });
    }
    Some(drawn)
}

/// The operating system's random numbers.
fn os_random() -> Option<u32> {
    let mut bytes = [0u8; 4];
    OsRng.try_fill_bytes(&mut bytes).ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// What an asked reading comes to.
enum Outcome {
    Read(Box<Answer>),
    /// The spread waits for a Moon that is not there.
    Closed,
}

fn answer(
    asked: &Asked,
    now: DateTime<Utc>,
    moons: Option<(Window, Window)>,
    next: &mut impl FnMut() -> Option<u32>,
) -> Result<Outcome> {
    let spread = spreads::named(&asked.spread).ok_or(Error::Invalid)?;
    let area = match asked.area.as_deref() {
        None => None,
        Some(id) if spread.area => Some(deck::deck().area(id).ok_or(Error::Invalid)?),
        Some(_) => return Err(Error::Invalid),
    };
    let moon = match spread.moon {
        None => None,
        Some(_) => Some(
            moons
                .and_then(|m| window_of(spread, m))
                .ok_or(Error::Unavailable)?,
        ),
    };
    if moon.is_some_and(|w| !w.open) {
        return Ok(Outcome::Closed);
    }
    let drawn = deal(spread, next).ok_or(Error::Unavailable)?;
    let reading = reading::read(spread, &drawn, &reading::Context { area, now, moon });
    Ok(Outcome::Read(Box::new(Answer {
        success: true,
        reading,
    })))
}

async fn read(
    State(s): State<Platform>,
    headers: HeaderMap,
    strict::Json(asked): strict::Json<Asked>,
) -> Result<Response> {
    let spread = spreads::named(&asked.spread).ok_or(Error::Invalid)?;
    if requires_pro(spread) {
        s.require_subscription(&headers).await?;
    }
    let now = Utc::now();
    let moons = if spread.moon.is_some() {
        Some(windows(now).await?)
    } else {
        None
    };
    Ok(match answer(&asked, now, moons, &mut os_random)? {
        Outcome::Read(answer) => Json(*answer).into_response(),
        Outcome::Closed => refused(
            StatusCode::CONFLICT,
            "MOON_NOT_THERE",
            "This spread opens with the Moon. It is not open yet.",
        ),
    })
}

#[cfg(test)]
mod tests;
