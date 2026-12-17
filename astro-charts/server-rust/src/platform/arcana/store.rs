//! Where the game is kept: the character, its runs and what they earned.
//!
//! A move is one read and one write. The write names the revision it was
//! made from, so two requests for the same move cannot both land, and
//! everything a move secures (XP, the chapter it opens, the day's score, a
//! duel's record) is written by the same statement that moves the run. XP is
//! only ever added through the ledger, whose key is the place it was earned
//! at: a place pays once, whatever is retried.
use super::{
    campaigns::{self, JourneyPath},
    equipment::{self, Equipment},
    progression,
    road::{Kind, Outcome, Run, Step},
    rules::{self, Charm, Kit, Sixth, Third},
    sky::{self, Birth, Sky},
    tarot::Tarot,
    view,
};
use crate::{
    flight,
    platform::{Error, Platform, Result},
};
use argon2::password_hash::rand_core::{OsRng, RngCore};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use secrecy::ExposeSecret;
use sqlx::Row;
use std::sync::LazyLock;

/// The game's tables. All new, and every row goes with its account.
pub(in crate::platform) const TABLES: &str = "CREATE TABLE IF NOT EXISTS arcana_profiles (
 user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
 avatar SMALLINT NOT NULL,
 birth BYTEA NOT NULL,
 xp INTEGER NOT NULL DEFAULT 0,
 chapter SMALLINT NOT NULL DEFAULT 1,
 third SMALLINT,
 sixth SMALLINT,
 trained BOOLEAN NOT NULL DEFAULT FALSE,
 sky BYTEA,
 met SMALLINT[] NOT NULL DEFAULT '{}',
 runs INTEGER NOT NULL DEFAULT 0,
 wins INTEGER NOT NULL DEFAULT 0,
 loadout SMALLINT[] NOT NULL DEFAULT '{}',
 created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS arcana_runs (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 kind SMALLINT NOT NULL,
 id VARCHAR(36) NOT NULL,
 revision INTEGER NOT NULL DEFAULT 0,
 state BYTEA NOT NULL,
 last BYTEA,
 updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (user_id, kind)
);
CREATE TABLE IF NOT EXISTS arcana_rewards (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 run_id VARCHAR(96) NOT NULL,
 node SMALLINT NOT NULL,
 xp INTEGER NOT NULL,
 created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (user_id, run_id, node)
);
CREATE TABLE IF NOT EXISTS arcana_history (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 run_id VARCHAR(36) NOT NULL,
 kind SMALLINT NOT NULL,
 avatar SMALLINT NOT NULL,
 rules SMALLINT NOT NULL,
 chapter SMALLINT NOT NULL,
 outcome SMALLINT NOT NULL,
 hard SMALLINT NOT NULL,
 easy SMALLINT NOT NULL,
 rounds INTEGER NOT NULL,
 grounds INTEGER NOT NULL,
 backlashes INTEGER NOT NULL,
 hp SMALLINT NOT NULL,
 score INTEGER NOT NULL DEFAULT 0,
 foe SMALLINT,
 ended_at TIMESTAMPTZ NOT NULL DEFAULT now(),
 PRIMARY KEY (user_id, run_id)
);
CREATE TABLE IF NOT EXISTS arcana_duels (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 rival_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 wins INTEGER NOT NULL DEFAULT 0,
 losses INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY (user_id, rival_id)
);
CREATE INDEX IF NOT EXISTS arcana_duels_rival_idx ON arcana_duels (rival_id);
CREATE TABLE IF NOT EXISTS arcana_trials (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 day DATE NOT NULL,
 score INTEGER NOT NULL,
 cleared BOOLEAN NOT NULL DEFAULT FALSE,
 PRIMARY KEY (user_id, day)
);
CREATE TABLE IF NOT EXISTS arcana_equipment (
 user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
 equipped SMALLINT[] NOT NULL DEFAULT '{}',
 unlocked SMALLINT[] NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS arcana_campaigns (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 path VARCHAR(16) NOT NULL,
 next_chapter SMALLINT NOT NULL DEFAULT 1,
 PRIMARY KEY(user_id,path)
)";

/// Additive upgrade for already-running installations. An absent row means
/// the starter wand; an existing empty selection means deliberately unequipped.
pub(in crate::platform) const EQUIPMENT_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS arcana_equipment (
 user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
 equipped SMALLINT[] NOT NULL DEFAULT '{}',
 unlocked SMALLINT[] NOT NULL DEFAULT '{}'
)";

pub(in crate::platform) const CAMPAIGN_TABLE: &str = "CREATE TABLE IF NOT EXISTS arcana_campaigns (
 user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 path VARCHAR(16) NOT NULL,
 next_chapter SMALLINT NOT NULL DEFAULT 1,
 PRIMARY KEY(user_id,path)
)";

pub(in crate::platform) const LOADOUT_COLUMN: &str =
    "ALTER TABLE arcana_profiles ADD COLUMN IF NOT EXISTS loadout SMALLINT[] NOT NULL DEFAULT '{}'";

const fn kind_code(kind: Kind) -> i16 {
    match kind {
        Kind::Journey => 0,
        Kind::Training => 1,
        Kind::Gate => 2,
        Kind::Duel => 3,
    }
}
const fn kind_of(code: i16) -> Option<Kind> {
    Some(match code {
        0 => Kind::Journey,
        1 => Kind::Training,
        2 => Kind::Gate,
        3 => Kind::Duel,
        _ => return None,
    })
}
const fn outcome_code(outcome: Outcome) -> i16 {
    match outcome {
        Outcome::Won => 0,
        Outcome::Lost => 1,
        Outcome::Left => 2,
        Outcome::Retired => 3,
    }
}

/// A character as it is kept.
pub(super) struct Profile {
    pub avatar: u8,
    /// The birth the game was begun with. Never the account's profile.
    pub birth: Birth,
    pub xp: u32,
    /// The highest chapter open. One past the last when the realm is done.
    pub chapter: u8,
    pub third: Option<Third>,
    pub sixth: Option<Sixth>,
    pub trained: bool,
    /// The last reading of the sky.
    pub sky: Option<Sky>,
    /// Enemies met, by their place among the kinds, tales by 100 and theirs,
    /// and pairs of charms found to work together (`view::pair_code`).
    pub met: Vec<i16>,
    pub runs: u32,
    pub wins: u32,
    /// Earned keepsakes for future Journeys only. A started run keeps its copy.
    pub loadout: Vec<Charm>,
    pub equipment: equipment::Loadout,
    pub unlocked_equipment: Vec<i16>,
    pub checkpoints: Vec<(JourneyPath, u8)>,
}
impl Profile {
    /// What the character brings to a new run.
    pub(super) fn kit(&self) -> Kit {
        Kit {
            avatar: self.avatar,
            third: self.third,
            sixth: self.sixth,
            ..Kit::default()
        }
    }
    pub(super) fn shown(&self) -> view::Shown {
        view::Shown {
            avatar: self.avatar,
            xp: self.xp,
            third: self.third,
            sixth: self.sixth,
            trained: self.trained,
            runs: self.runs,
            wins: self.wins,
        }
    }
}

/// A run as it is kept.
#[derive(Clone)]
pub(super) struct Saved {
    pub kind: Kind,
    pub id: String,
    pub revision: i32,
    pub run: Run,
    /// The move that made this revision, so the same move sent twice is
    /// answered once.
    pub last: Option<Vec<u8>>,
}

/// Everything the hub shows, from one statement.
pub(super) struct Home {
    pub profile: Profile,
    pub runs: Vec<Saved>,
    /// Kinds whose saved run was begun under rules no longer played by.
    pub retired: Vec<Kind>,
    /// Today's Daily Gate: the best score, and whether it was cleared.
    pub trial: Option<(u32, bool)>,
}

pub(super) fn seal(s: &Platform, birth: &Birth) -> Result<Vec<u8>> {
    let text = serde_json::to_string(birth).map_err(|_| Error::Unavailable)?;
    s.vault
        .encrypt(&text.into())
        .map_err(|_| Error::Unavailable)
}
/// Opens a sealed birth for the account it was sealed for, and no other.
fn unseal(s: &Platform, user: &str, sealed: &[u8]) -> Result<Birth> {
    let text = s.vault.decrypt(sealed).map_err(|_| Error::Unavailable)?;
    let birth: Birth =
        serde_json::from_str(text.expose_secret()).map_err(|_| Error::Unavailable)?;
    if birth.owner == user {
        Ok(birth)
    } else {
        Err(Error::Unavailable)
    }
}

pub(super) fn encode(run: &Run) -> Result<Vec<u8>> {
    // Named, so a later build that adds a field still reads what this one kept.
    rmp_serde::to_vec_named(run).map_err(|_| Error::Unavailable)
}
/// A saved run, or `None` when it cannot be played on: it was begun under
/// other rules, or kept in a shape this build does not read.
fn decode(state: &[u8]) -> Option<Run> {
    rmp_serde::from_slice::<Run>(state)
        .ok()
        .filter(|run| run.rules == rules::RULES)
}

fn small(n: Option<i16>) -> Option<u8> {
    n.and_then(|n| u8::try_from(n).ok())
}
fn count(n: i32) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

/// Decode stored gear without turning unknown IDs, repeated slots or locked
/// items into another item. Only a genuinely absent row receives the starter.
fn decoded_equipment(xp: u32, codes: Option<&[i16]>, unlocked: &[i16]) -> equipment::Loadout {
    let Some(codes) = codes else {
        return equipment::Loadout {
            attack: Some(Equipment::EmberWand),
            defence: None,
        };
    };
    let chosen = equipment::Loadout::decode(codes);
    if chosen.codes().len() == codes.len() && equipment::valid(chosen, xp, unlocked) {
        chosen
    } else {
        equipment::Loadout::default()
    }
}

fn profile(s: &Platform, user: &str, row: &sqlx::postgres::PgRow) -> Result<Profile> {
    let sealed: Vec<u8> = row.try_get("birth")?;
    let sky: Option<Vec<u8>> = row.try_get("sky")?;
    let equipment: Option<Vec<i16>> = row.try_get("equipment")?;
    let unlocked_equipment = row
        .try_get::<Option<Vec<i16>>, _>("unlocked_equipment")?
        .unwrap_or_default();
    let equipment = decoded_equipment(
        count(row.try_get("xp")?),
        equipment.as_deref(),
        &unlocked_equipment,
    );
    Ok(Profile {
        avatar: small(Some(row.try_get("avatar")?)).ok_or(Error::Unavailable)? % rules::AVATARS,
        birth: unseal(s, user, &sealed)?,
        xp: count(row.try_get("xp")?),
        chapter: small(Some(row.try_get("chapter")?)).unwrap_or(1),
        third: match row.try_get::<Option<i16>, _>("third")? {
            Some(0) => Some(Third::Hp),
            Some(1) => Some(Third::Strike),
            _ => None,
        },
        sixth: match row.try_get::<Option<i16>, _>("sixth")? {
            Some(0) => Some(Sixth::Guard),
            Some(1) => Some(Sixth::Ground),
            _ => None,
        },
        trained: row.try_get("trained")?,
        // A reading kept in a shape this build does not read is read again.
        sky: sky.and_then(|bytes| rmp_serde::from_slice(&bytes).ok()),
        met: row.try_get("met")?,
        runs: count(row.try_get("runs")?),
        wins: count(row.try_get("wins")?),
        loadout: progression::decode(
            count(row.try_get("xp")?),
            &row.try_get::<Vec<i16>, _>("loadout")?,
        ),
        equipment,
        unlocked_equipment,
        checkpoints: Vec::new(),
    })
}

/// The character, its runs and today's Daily Gate, or `None` when the member
/// has not begun. A run that can no longer be played is removed here: what it
/// earned is already in the ledger.
pub(super) async fn home(s: &Platform, user: &str, day: NaiveDate) -> Result<Option<Home>> {
    let rows = sqlx::query(
        "SELECT p.avatar, p.birth, p.xp, p.chapter, p.third, p.sixth, p.trained, p.sky, p.met, p.runs, p.wins, p.loadout, e.equipped AS equipment, e.unlocked AS unlocked_equipment, \
         r.kind, r.id, r.revision, r.state, r.last, t.score, t.cleared \
         FROM arcana_profiles p \
         LEFT JOIN arcana_equipment e ON e.user_id = p.user_id \
         LEFT JOIN arcana_runs r ON r.user_id = p.user_id \
         LEFT JOIN arcana_trials t ON t.user_id = p.user_id AND t.day = $2 \
         WHERE p.user_id = $1",
    )
    .bind(user)
    .bind(day)
    .fetch_all(&s.db.pool)
    .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let mut home = Home {
        profile: profile(s, user, first)?,
        runs: Vec::new(),
        retired: Vec::new(),
        trial: first
            .try_get::<Option<i32>, _>("score")?
            .map(|score| Ok::<_, Error>((count(score), first.try_get("cleared")?)))
            .transpose()?,
    };
    for row in &rows {
        let Some(kind) = row.try_get::<Option<i16>, _>("kind")?.and_then(kind_of) else {
            continue;
        };
        let (id, state): (String, Vec<u8>) = (row.try_get("id")?, row.try_get("state")?);
        match decode(&state) {
            Some(run) => home.runs.push(Saved {
                kind,
                id,
                revision: row.try_get("revision")?,
                run,
                last: row.try_get("last")?,
            }),
            None => {
                retire(s, user, kind, &id).await?;
                home.retired.push(kind);
            }
        }
    }
    for row in sqlx::query("SELECT path,next_chapter FROM arcana_campaigns WHERE user_id=$1")
        .bind(user)
        .fetch_all(&s.db.pool)
        .await?
    {
        let path: String = row.try_get("path")?;
        if let Ok(path) = serde_json::from_value::<JourneyPath>(serde_json::Value::String(path)) {
            let next = small(Some(row.try_get("next_chapter")?))
                .unwrap_or(1)
                .clamp(1, path.chapter_count() + 1);
            home.profile.checkpoints.push((path, next));
        }
    }
    Ok(Some(home))
}

pub(super) fn campaign_next(profile: &Profile, path: JourneyPath) -> u8 {
    let next = profile
        .checkpoints
        .iter()
        .find(|(p, _)| *p == path)
        .map_or(1, |(_, n)| *n);
    if path == JourneyPath::Arcana {
        next.max(profile.chapter).clamp(1, path.chapter_count() + 1)
    } else {
        next.clamp(1, path.chapter_count() + 1)
    }
}
pub(super) fn campaign_view(home: &Home) -> serde_json::Value {
    let active = home
        .runs
        .iter()
        .find(|saved| saved.kind == Kind::Journey && saved.run.outcome.is_none());
    serde_json::json!({"paths":JourneyPath::ALL.into_iter().map(|path|{
        let next=campaign_next(&home.profile,path);let count=path.chapter_count();
        serde_json::json!({"id":path.id(),"name":path.name(),"text":path.text(),"chapterCount":count,"nextChapter":next.min(count),"completedChapters":next.saturating_sub(1).min(count),"completed":next>count,"active":active.is_some_and(|run|run.run.content_revision>=6&&run.run.journey_path==path),"chapters":campaigns::chapters_view(path,next).into_iter().enumerate().map(|(i,mut chapter)|{
            let code=super::road::mirror::mastery(path,(i+1) as u8);
            chapter["mastered"]=home.profile.met.contains(&i16::from(code)).into();
            chapter
        }).collect::<Vec<_>>()})
    }).collect::<Vec<_>>(),"activePath":active.filter(|run|run.run.content_revision>=6).map(|run|run.run.journey_path.id()),"activeLegacy":active.is_some_and(|run|run.run.content_revision<6)})
}

async fn retire(s: &Platform, user: &str, kind: Kind, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM arcana_runs WHERE user_id=$1 AND kind=$2 AND id=$3")
        .bind(user)
        .bind(kind_code(kind))
        .bind(id)
        .execute(&s.db.pool)
        .await?;
    Ok(())
}

/// One of the twenty-two from a byte of the operating system's randomness,
/// each as likely as any other: 242 is the largest multiple of 22 a byte
/// holds, and a byte from there up is thrown again.
fn pick(bytes: &[u8]) -> Option<u8> {
    bytes
        .iter()
        .find(|byte| **byte < 242)
        .map(|byte| byte % rules::AVATARS)
}
fn draw() -> Result<u8> {
    let mut bytes = [0u8; 16];
    loop {
        OsRng
            .try_fill_bytes(&mut bytes)
            .map_err(|_| Error::Unavailable)?;
        if let Some(avatar) = pick(&bytes) {
            return Ok(avatar);
        }
    }
}
/// A seed for a road's dice.
pub(super) fn seed() -> Result<u64> {
    let mut bytes = [0u8; 8];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    Ok(u64::from_le_bytes(bytes))
}

/// Begins the game for an account: draws its character and seals the birth
/// it will be played with. Whatever is sent twice or at the same moment, an
/// account has one character: the first row written stays, and every caller
/// is told that one.
pub(super) async fn begin(s: &Platform, user: &str, birth: &Birth) -> Result<u8> {
    let drawn = draw()?;
    let made: Option<i16> = sqlx::query_scalar(
        "INSERT INTO arcana_profiles (user_id, avatar, birth) VALUES ($1,$2,$3) \
         ON CONFLICT (user_id) DO NOTHING RETURNING avatar",
    )
    .bind(user)
    .bind(i16::from(drawn))
    .bind(seal(s, birth)?)
    .fetch_optional(&s.db.pool)
    .await?;
    let kept = match made {
        Some(avatar) => avatar,
        // Already begun, a moment ago or long ago: that character stands.
        None => {
            sqlx::query_scalar("SELECT avatar FROM arcana_profiles WHERE user_id=$1")
                .bind(user)
                .fetch_one(&s.db.pool)
                .await?
        }
    };
    small(Some(kept))
        .map(|avatar| avatar % rules::AVATARS)
        .ok_or(Error::Unavailable)
}

/// Readings of the sky in flight, one per member.
static SKIES: LazyLock<flight::Group<String, Option<Sky>>> = LazyLock::new(flight::Group::new);

/// The sky a new adventure would be played under, and whether it is an older
/// reading shown because the sky could not be read just now. `None` when
/// there is nothing honest to play under: the reading failed and nothing
/// recent enough is kept. No neutral sky is ever put in its place.
///
/// A reading is kept for half an hour (`sky::FRESH`), so the ephemeris is
/// asked at most twice an hour for a member however often the hub is opened,
/// and never for a card. The work runs off the async threads, in one of the
/// service's CPU slots, once for callers that ask together.
pub(super) async fn sky(
    s: &Platform,
    user: &str,
    profile: &Profile,
    now: DateTime<Utc>,
) -> Option<(Sky, bool)> {
    let age = |sky: &Sky| now.timestamp() - sky.at;
    if let Some(kept) = profile.sky.as_ref()
        && (0..sky::FRESH).contains(&age(kept))
    {
        return Some((kept.clone(), false));
    }
    let read = SKIES
        .run(user.to_owned(), || async {
            let permit = s.core.cpu_permit().await?;
            let birth = profile.birth.clone();
            let read = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                sky::read(&birth, now)
            })
            .await
            .ok()?
            .ok()?;
            // Kept for the visits of the next half hour. If keeping it
            // fails, the next visit reads the sky once more and no more.
            if let Ok(bytes) = rmp_serde::to_vec_named(&read) {
                let _ = sqlx::query("UPDATE arcana_profiles SET sky=$2 WHERE user_id=$1")
                    .bind(user)
                    .bind(bytes)
                    .execute(&s.db.pool)
                    .await;
            }
            Some(read)
        })
        .await;
    match read {
        Some(read) => Some((read, false)),
        None => {
            tracing::warn!(
                error_code = "arcana_sky_unavailable",
                "The sky of an adventure could not be read"
            );
            profile
                .sky
                .clone()
                .filter(|kept| (0..=sky::KEPT).contains(&age(kept)))
                .map(|kept| (kept, true))
        }
    }
}

/// Keeps a new run in the place of its kind. `replaces` is the finished run
/// seen there, if any: the place is only taken when it still holds that one,
/// so of two starts sent together one is kept and the other is told.
pub(super) async fn start(
    s: &Platform,
    user: &str,
    kind: Kind,
    id: &str,
    run: &Run,
    replaces: Option<&str>,
) -> Result<Option<Run>> {
    // Loadout changes and starts serialize on the same account row. Read
    // the equipment after acquiring that lock, so the saved run and the
    // returned run always use the selection that actually won the race.
    let mut tx = s.db.pool.begin().await?;
    let row = sqlx::query("SELECT xp, loadout FROM arcana_profiles WHERE user_id=$1 FOR UPDATE")
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::NotFound)?;
    let mut snapshot = run.clone();
    if kind == Kind::Journey {
        snapshot.kit.charms = progression::decode(
            count(row.try_get("xp")?),
            &row.try_get::<Vec<i16>, _>("loadout")?,
        );
    }
    if kind == Kind::Journey && snapshot.content_revision >= 5 {
        let gear = sqlx::query("SELECT equipped, unlocked FROM arcana_equipment WHERE user_id=$1")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
        let codes = gear
            .as_ref()
            .map(|gear| gear.try_get::<Vec<i16>, _>("equipped"))
            .transpose()?;
        let unlocked = gear
            .as_ref()
            .map(|gear| gear.try_get::<Vec<i16>, _>("unlocked"))
            .transpose()?
            .unwrap_or_default();
        snapshot.kit.equipment =
            decoded_equipment(count(row.try_get("xp")?), codes.as_deref(), &unlocked);
    }
    if kind == Kind::Journey && snapshot.content_revision >= 6 {
        let xp = count(row.try_get("xp")?);
        snapshot.kit.tarot = Tarot::ALL
            .into_iter()
            .filter(|card| card.open(xp))
            .collect();
    }
    let done = sqlx::query(
        "INSERT INTO arcana_runs (user_id, kind, id, revision, state) VALUES ($1,$2,$3,0,$4) \
         ON CONFLICT (user_id, kind) DO UPDATE SET id=EXCLUDED.id, revision=0, state=EXCLUDED.state, last=NULL, updated_at=now() \
         WHERE arcana_runs.id = $5",
    )
    .bind(user)
    .bind(kind_code(kind))
    .bind(id)
    .bind(encode(&snapshot)?)
    .bind(replaces)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((done.rows_affected() == 1).then_some(snapshot))
}

pub(super) enum LoadoutResult {
    Saved,
    Active,
    Missing,
    Refused(progression::Refused),
    InvalidEquipment,
}

/// A selection changes only between Journeys. The same row lock as start()
/// prevents a new adventure from observing half of this decision.
#[cfg(test)]
pub(super) async fn equip(s: &Platform, user: &str, charms: &[Charm]) -> Result<LoadoutResult> {
    equip_with_equipment(s, user, charms, None).await
}

/// Older clients omit gear and keep their current equipment. An explicit
/// empty object unequips both slots. Validation and both selections commit
/// under the same profile lock used when starting a Journey.
pub(super) async fn equip_with_equipment(
    s: &Platform,
    user: &str,
    charms: &[Charm],
    chosen_equipment: Option<equipment::Loadout>,
) -> Result<LoadoutResult> {
    let mut tx = s.db.pool.begin().await?;
    let Some(xp) =
        sqlx::query_scalar::<_, i32>("SELECT xp FROM arcana_profiles WHERE user_id=$1 FOR UPDATE")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?
    else {
        return Ok(LoadoutResult::Missing);
    };
    let current: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT state FROM arcana_runs WHERE user_id=$1 AND kind=$2")
            .bind(user)
            .bind(kind_code(Kind::Journey))
            .fetch_optional(&mut *tx)
            .await?;
    if current
        .as_deref()
        .and_then(decode)
        .is_some_and(|run| run.outcome.is_none())
    {
        return Ok(LoadoutResult::Active);
    }
    if let Err(why) = progression::validate(count(xp), charms) {
        return Ok(LoadoutResult::Refused(why));
    }
    if let Some(chosen) = chosen_equipment {
        let unlocked = sqlx::query_scalar::<_, Vec<i16>>(
            "SELECT unlocked FROM arcana_equipment WHERE user_id=$1",
        )
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or_default();
        if !equipment::valid(chosen, count(xp), &unlocked) {
            return Ok(LoadoutResult::InvalidEquipment);
        }
        sqlx::query("INSERT INTO arcana_equipment(user_id,equipped) VALUES($1,$2) ON CONFLICT(user_id) DO UPDATE SET equipped=EXCLUDED.equipped")
            .bind(user)
            .bind(chosen.codes())
            .execute(&mut *tx)
            .await?;
    }
    let codes: Vec<i16> = charms.iter().map(|charm| *charm as i16).collect();
    sqlx::query("UPDATE arcana_profiles SET loadout=$2 WHERE user_id=$1")
        .bind(user)
        .bind(codes)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(LoadoutResult::Saved)
}

/// What `load` found in the place of a kind.
pub(super) enum Loaded {
    Run(Box<Saved>),
    /// A run begun under other rules was there, and has been closed.
    Retired,
}
pub(super) async fn load(s: &Platform, user: &str, kind: Kind) -> Result<Option<Loaded>> {
    let Some(row) = sqlx::query(
        "SELECT id, revision, state, last FROM arcana_runs WHERE user_id=$1 AND kind=$2",
    )
    .bind(user)
    .bind(kind_code(kind))
    .fetch_optional(&s.db.pool)
    .await?
    else {
        return Ok(None);
    };
    let (id, state): (String, Vec<u8>) = (row.try_get("id")?, row.try_get("state")?);
    Ok(Some(match decode(&state) {
        Some(run) => Loaded::Run(Box::new(Saved {
            kind,
            id,
            revision: row.try_get("revision")?,
            run,
            last: row.try_get("last")?,
        })),
        None => {
            retire(s, user, kind, &id).await?;
            Loaded::Retired
        }
    }))
}

/// The ledger's name for what a run pays. A road pays at each of its places.
/// A Daily Gate pays once a day and a duel once a day for each friend, so
/// theirs is the day's name, whichever run earned it.
pub(super) fn ledger(saved: &Saved, today: NaiveDate) -> String {
    match (saved.kind, &saved.run.rival) {
        (Kind::Gate, _) => format!("gate:{}", saved.run.day.unwrap_or_default()),
        (Kind::Duel, Some(rival)) => format!("duel:{today}:{}", rival.id),
        _ => saved.id.clone(),
    }
}
/// Whether the ledger has already paid under that name.
pub(super) async fn paid(s: &Platform, user: &str, ledger: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM arcana_rewards WHERE user_id=$1 AND run_id=$2)",
    )
    .bind(user)
    .bind(ledger)
    .fetch_one(&s.db.pool)
    .await?)
}

/// What a kept move changed on the character, when it changed anything.
pub(super) struct Kept {
    /// The character's XP after the move, and how much of it the move paid.
    pub xp: Option<(u32, u32)>,
}

/// Keeps a move: the run as it now stands, at the next revision, with what
/// the move secured. `None` when the run has moved on since `saved` was read:
/// nothing was written.
pub(super) async fn save(
    s: &Platform,
    user: &str,
    saved: &Saved,
    run: &Run,
    last: &[u8],
    step: &Step,
    ledger: &str,
) -> Result<Option<Kept>> {
    let state = encode(run)?;
    let kind = kind_code(saved.kind);
    let Some(outcome) = run.outcome.filter(|_| saved.run.outcome.is_none()) else {
        if step.rewards.is_empty() && step.unlock.is_none() {
            let moved = sqlx::query(
                "UPDATE arcana_runs SET state=$5, revision=revision+1, last=$6, updated_at=now() \
                 WHERE user_id=$1 AND kind=$2 AND id=$3 AND revision=$4",
            )
            .bind(user)
            .bind(kind)
            .bind(&saved.id)
            .bind(saved.revision)
            .bind(state)
            .bind(last)
            .execute(&s.db.pool)
            .await?;
            return Ok((moved.rows_affected() == 1).then_some(Kept { xp: None }));
        }
        return settle(s, user, saved, run, (state, last), step, ledger, None).await;
    };
    settle(
        s,
        user,
        saved,
        run,
        (state, last),
        step,
        ledger,
        Some(outcome),
    )
    .await
}

/// The write of a move that secures something or ends the run: one
/// statement, so the run, the ledger, the character and the records move
/// together or not at all.
#[allow(clippy::too_many_arguments)]
async fn settle(
    s: &Platform,
    user: &str,
    saved: &Saved,
    run: &Run,
    (state, last): (Vec<u8>, &[u8]),
    step: &Step,
    ledger: &str,
    ended: Option<Outcome>,
) -> Result<Option<Kept>> {
    let won = ended == Some(Outcome::Won);
    let counted = ended.is_some() && matches!(saved.kind, Kind::Journey | Kind::Gate);
    let (hard, easy) = run.sky.as_ref().map_or((0, 0), Sky::leaning);
    // The equipment is a lasting unlock; XP remains a normal reward of this
    // road's trial node, so a new adventure can earn progress again.
    let nodes: Vec<i16> = step.rewards.iter().map(|r| i16::from(r.node)).collect();
    let xps: Vec<i32> = step
        .rewards
        .iter()
        .map(|r| i32::try_from(r.xp).unwrap_or(0))
        .collect();
    // A Daily Gate that ended, however it ended, is the day's attempt.
    let trial = (ended.is_some() && saved.kind == Kind::Gate)
        .then(|| run.day.and_then(NaiveDate::from_num_days_from_ce_opt))
        .flatten();
    // A duel that ended is a win or a loss. One left is a loss.
    let rival = run
        .rival
        .as_ref()
        .filter(|_| ended.is_some() && saved.kind == Kind::Duel)
        .map(|rival| rival.id.as_str());
    // A real battle counts for the player who completed it. One loss
    // fills slot one, a win fills both. Replays across all chapters and
    // friends compete for those same slots for the rest of the UTC day.
    let light = if !run.practicing()
        && run.totals.rounds > 0
        && (saved.kind == Kind::Journey || rival.is_some())
    {
        match ended {
            Some(Outcome::Won) => 2_i32,
            Some(Outcome::Lost) => 1,
            _ => 0,
        }
    } else {
        0
    };
    let opens = if won
        && saved.kind == Kind::Journey
        && (run.content_revision < 6 || run.journey_path == JourneyPath::Arcana)
    {
        i16::from(run.chapter) + 1
    } else {
        0
    };
    // What the run met goes to the codex when it ends: its enemies and
    // tales, and each pair of charms that worked in the same round.
    let met: Vec<i16> = if ended.is_some() {
        run.met
            .iter()
            .map(|met| i16::from(*met))
            .chain(
                run.totals
                    .pairs
                    .iter()
                    .map(|(a, b)| view::pair_code(*a, *b)),
            )
            .collect()
    } else {
        Vec::new()
    };
    // Discoveries are unique. A rematch can end the run against an earlier foe.
    let fell_to = run
        .fell_to
        .filter(|_| ended == Some(Outcome::Lost))
        .map(i16::from);
    let row = sqlx::query(
        "WITH moved AS (\
           UPDATE arcana_runs SET state=$5, revision=revision+1, last=$6, updated_at=now() \
           WHERE user_id=$1 AND kind=$2 AND id=$3 AND revision=$4 RETURNING 1\
         ), paid AS (\
           INSERT INTO arcana_rewards (user_id, run_id, node, xp) \
           SELECT $1, $7, r.node, r.xp FROM unnest($8::smallint[], $9::int[]) AS r(node, xp) \
           WHERE EXISTS (SELECT 1 FROM moved) \
           ON CONFLICT DO NOTHING RETURNING run_id, node, xp\
         ), unlocked AS (\
           INSERT INTO arcana_equipment(user_id,equipped,unlocked) \
           SELECT $1, ARRAY[0]::smallint[], ARRAY[$32::smallint] \
           WHERE $32::smallint IS NOT NULL AND EXISTS(SELECT 1 FROM moved) \
             AND EXISTS(SELECT 1 FROM paid WHERE run_id=$7 AND node=$33::smallint AND xp>0) \
           ON CONFLICT(user_id) DO UPDATE SET unlocked = ARRAY(SELECT DISTINCT value FROM unnest(arcana_equipment.unlocked || EXCLUDED.unlocked) AS value ORDER BY value)\
         ), progressed AS (\
           INSERT INTO arcana_campaigns(user_id,path,next_chapter) \
           SELECT $1,$34::varchar,$35::smallint WHERE $34::varchar IS NOT NULL AND EXISTS(SELECT 1 FROM moved) \
             AND EXISTS(SELECT 1 FROM paid WHERE run_id=$7 AND node=$33::smallint AND xp>0) \
           ON CONFLICT(user_id,path) DO UPDATE SET next_chapter=GREATEST(arcana_campaigns.next_chapter,EXCLUDED.next_chapter)\
         ), told AS (\
           INSERT INTO arcana_history (user_id, run_id, kind, avatar, rules, chapter, outcome, hard, easy, rounds, grounds, backlashes, hp, score, foe) \
           SELECT $1, $3, $2, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $31::smallint \
           WHERE $13::smallint IS NOT NULL AND EXISTS (SELECT 1 FROM moved) \
           ON CONFLICT DO NOTHING\
         ), earned_light AS (\
           INSERT INTO arcana_light_earned (user_id, day, kind, slot) \
           SELECT $1, (now() AT TIME ZONE 'UTC')::date, $2, slot FROM moved \
           CROSS JOIN generate_series(1, $36::integer) AS earned(slot) \
           ON CONFLICT DO NOTHING\
         ), trial AS (\
           INSERT INTO arcana_trials (user_id, day, score, cleared) \
           SELECT $1, $21, $20, $22 WHERE $21::date IS NOT NULL AND EXISTS (SELECT 1 FROM moved) \
           ON CONFLICT (user_id, day) DO UPDATE SET score = GREATEST(arcana_trials.score, EXCLUDED.score), cleared = arcana_trials.cleared OR EXCLUDED.cleared\
         ), duel AS (\
           INSERT INTO arcana_duels (user_id, rival_id, wins, losses) \
           SELECT $1, $23, $24, $25 WHERE $23::varchar IS NOT NULL AND EXISTS (SELECT 1 FROM moved) \
           ON CONFLICT (user_id, rival_id) DO UPDATE SET wins = arcana_duels.wins + EXCLUDED.wins, losses = arcana_duels.losses + EXCLUDED.losses\
         ) \
         UPDATE arcana_profiles SET \
           xp = xp + COALESCE((SELECT sum(xp) FROM paid), 0)::int, \
           chapter = GREATEST(chapter, $26), \
           trained = trained OR $27, \
           runs = runs + $28, \
           wins = wins + $29, \
           met = ARRAY(SELECT DISTINCT m FROM unnest(met || $30::smallint[]) AS m ORDER BY m) \
         WHERE user_id=$1 AND EXISTS (SELECT 1 FROM moved) \
         RETURNING xp, COALESCE((SELECT sum(xp) FROM paid), 0)::int AS paid",
    )
    .bind(user)
    .bind(kind_code(saved.kind))
    .bind(&saved.id)
    .bind(saved.revision)
    .bind(state)
    .bind(last)
    .bind(ledger)
    .bind(nodes)
    .bind(xps)
    .bind(i16::from(run.kit.avatar))
    .bind(i16::try_from(run.rules).unwrap_or(i16::MAX))
    .bind(i16::from(run.chapter))
    .bind(ended.map(outcome_code))
    .bind(i16::from(hard))
    .bind(i16::from(easy))
    .bind(i32::from(run.totals.rounds))
    .bind(i32::from(run.totals.grounds))
    .bind(i32::from(run.totals.backlashes))
    .bind(run.hp)
    .bind(i32::try_from(run.score).unwrap_or(i32::MAX))
    .bind(trial)
    .bind(won)
    .bind(rival)
    .bind(i32::from(won))
    .bind(i32::from(!won))
    .bind(opens.min(i16::from(super::road::CHAPTERS) + 1))
    .bind(won && saved.kind == Kind::Training)
    .bind(i32::from(counted))
    .bind(i32::from(counted && won))
    .bind(met)
    .bind(fell_to)
    .bind(step.unlock.map(|item| item as i16))
    .bind(i16::from(saved.run.step))
    .bind((won&&saved.kind==Kind::Journey&&run.content_revision>=6).then_some(run.journey_path.id()))
    .bind(i16::from(run.chapter.saturating_add(1).min(run.journey_path.chapter_count()+1)))
    .bind(light)
    .fetch_optional(&s.db.pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some(Kept {
        xp: Some((count(row.try_get("xp")?), count(row.try_get("paid")?))),
    }))
}

/// The XP a level begins at.
pub(super) fn xp_for(level: u8) -> u32 {
    (1..u32::from(level)).map(|l| 100 + 25 * (l - 1)).sum()
}

/// Sets a talent, at its level or above. It can be changed whenever the
/// member likes: a run already begun keeps the one it began with.
pub(super) async fn choose(
    s: &Platform,
    user: &str,
    third: Option<Third>,
    sixth: Option<Sixth>,
) -> Result<bool> {
    let (column, value, level) = match (third, sixth) {
        (Some(third), None) => ("third", third as i16, view::THIRD_AT),
        (None, Some(sixth)) => ("sixth", sixth as i16, view::SIXTH_AT),
        _ => return Err(Error::Invalid),
    };
    let done = sqlx::query(&format!(
        "UPDATE arcana_profiles SET {column}=$2 WHERE user_id=$1 AND xp >= $3"
    ))
    .bind(user)
    .bind(value)
    .bind(i32::try_from(xp_for(level)).unwrap_or(i32::MAX))
    .execute(&s.db.pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// The name a member goes by among friends: the nick they chose, or the same
/// handle the social service gives one who has none.
fn display(nick: Option<String>, id: &str) -> String {
    nick.filter(|nick| !nick.is_empty()).unwrap_or_else(|| {
        let tail: String = id
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("seeker-{tail}")
    })
}

/// A friend who has a character.
pub(super) struct Friend {
    pub id: String,
    pub name: String,
    pub avatar: u8,
    pub xp: u32,
    pub third: Option<Third>,
    pub sixth: Option<Sixth>,
    /// The member's record against them, and theirs against the member.
    pub record: (u32, u32),
    pub theirs: (u32, u32),
    /// Whether today's XP for beating them is already taken.
    pub paid: bool,
    /// Their Daily Gate today.
    pub trial: Option<(u32, bool)>,
}
const FRIEND: &str = "u.id, u.nick, p.avatar, p.xp, p.third, p.sixth";
fn friend(row: &sqlx::postgres::PgRow) -> Result<Friend> {
    let id: String = row.try_get("id")?;
    Ok(Friend {
        name: display(row.try_get("nick")?, &id),
        id,
        avatar: small(Some(row.try_get("avatar")?)).ok_or(Error::Unavailable)? % rules::AVATARS,
        xp: count(row.try_get("xp")?),
        third: match row.try_get::<Option<i16>, _>("third")? {
            Some(0) => Some(Third::Hp),
            Some(1) => Some(Third::Strike),
            _ => None,
        },
        sixth: match row.try_get::<Option<i16>, _>("sixth")? {
            Some(0) => Some(Sixth::Guard),
            Some(1) => Some(Sixth::Ground),
            _ => None,
        },
        record: (0, 0),
        theirs: (0, 0),
        paid: false,
        trial: None,
    })
}
/// Whether two members are friends, as the social service keeps it.
const FRIENDS: &str = "EXISTS (SELECT 1 FROM friendships f WHERE ((f.requester_id=$1 AND f.addressee_id=u.id) OR (f.requester_id=u.id AND f.addressee_id=$1)) AND f.status='accepted')";

/// The member's friends who have a character, with the records between them
/// and today's Daily Gate. One statement.
pub(super) async fn friends(s: &Platform, user: &str, day: NaiveDate) -> Result<Vec<Friend>> {
    let rows = sqlx::query(&format!(
        "SELECT {FRIEND}, COALESCE(d.wins,0) AS wins, COALESCE(d.losses,0) AS losses, \
         COALESCE(b.wins,0) AS their_wins, COALESCE(b.losses,0) AS their_losses, t.score, t.cleared, \
         EXISTS(SELECT 1 FROM arcana_rewards w WHERE w.user_id=$1 AND w.run_id = 'duel:' || $3 || ':' || u.id) AS paid \
         FROM arcana_profiles p JOIN users u ON u.id = p.user_id \
         LEFT JOIN arcana_duels d ON d.user_id=$1 AND d.rival_id=u.id \
         LEFT JOIN arcana_duels b ON b.user_id=u.id AND b.rival_id=$1 \
         LEFT JOIN arcana_trials t ON t.user_id=u.id AND t.day=$2 \
         WHERE u.id <> $1 AND {FRIENDS} ORDER BY p.xp DESC, u.id LIMIT 200"
    ))
    .bind(user)
    .bind(day)
    .bind(day.to_string())
    .fetch_all(&s.db.pool)
    .await?;
    rows.iter()
        .map(|row| {
            let mut friend = friend(row)?;
            friend.record = (count(row.try_get("wins")?), count(row.try_get("losses")?));
            friend.theirs = (
                count(row.try_get("their_wins")?),
                count(row.try_get("their_losses")?),
            );
            friend.paid = row.try_get("paid")?;
            friend.trial = row
                .try_get::<Option<i32>, _>("score")?
                .map(|score| Ok::<_, Error>((count(score), row.try_get("cleared")?)))
                .transpose()?;
            Ok(friend)
        })
        .collect()
}

/// A friend's character to duel, or `None` when `rival` is not a friend of
/// the member or has no character.
pub(super) async fn rival(s: &Platform, user: &str, rival: &str) -> Result<Option<Friend>> {
    sqlx::query(&format!(
        "SELECT {FRIEND} FROM arcana_profiles p JOIN users u ON u.id = p.user_id \
         WHERE u.id = $2 AND u.id <> $1 AND {FRIENDS}"
    ))
    .bind(user)
    .bind(rival)
    .fetch_optional(&s.db.pool)
    .await?
    .as_ref()
    .map(friend)
    .transpose()
}

/// The day of a Daily Gate as its run keeps it.
pub(super) fn day_number(day: NaiveDate) -> i32 {
    day.num_days_from_ce()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_is_as_likely_as_any_other() {
        // Every byte there is: eleven of them for each of the twenty-two,
        // and the fourteen left over thrown again.
        let mut times = [0u32; 22];
        let mut again = 0;
        for byte in 0..=u8::MAX {
            match pick(&[byte]) {
                Some(avatar) => times[usize::from(avatar)] += 1,
                None => again += 1,
            }
        }
        assert_eq!(times, [11; 22]);
        assert_eq!(again, 14);
        // The first byte that can be used is the one used.
        assert_eq!(pick(&[250, 255, 23, 1]), Some(1));
        assert_eq!(pick(&[242, 243]), None);
        // The draw itself stays inside the roster.
        for _ in 0..500 {
            assert!(draw().unwrap() < rules::AVATARS);
        }
    }

    #[test]
    fn levels_begin_where_the_page_says_they_do() {
        assert_eq!([1, 2, 3, 6, 9].map(xp_for), [0, 100, 225, 750, 1500]);
        for level in 1..=12u8 {
            assert_eq!(view::level(xp_for(level)).0, level);
            assert_eq!(view::level(xp_for(level + 1) - 1).0, level);
        }
    }

    #[test]
    fn a_member_without_a_nick_goes_by_the_social_services_handle() {
        assert_eq!(display(Some("maya".into()), "user-12345678"), "maya");
        assert_eq!(display(None, "user-12345678"), "seeker-5678");
        assert_eq!(display(Some(String::new()), "abc"), "seeker-abc");
    }

    #[test]
    fn a_run_kept_under_other_rules_is_not_played_on() {
        let mut run = Run::training(3);
        assert_eq!(decode(&encode(&run).unwrap()), Some(run.clone()));
        run.rules += 1;
        assert_eq!(decode(&encode(&run).unwrap()), None);
        assert_eq!(decode(b"not a run"), None);
    }

    #[test]
    fn equipment_decoding_distinguishes_new_members_from_deliberate_unequipping() {
        let empty = equipment::Loadout::default();
        assert_eq!(
            decoded_equipment(0, None, &[]).attack,
            Some(Equipment::EmberWand)
        );
        assert_eq!(decoded_equipment(0, Some(&[]), &[]), empty);
        for codes in [vec![-1], vec![32000], vec![0, 0], vec![0, 1], vec![4]] {
            assert_eq!(decoded_equipment(0, Some(&codes), &[]), empty);
        }
        assert_eq!(
            decoded_equipment(0, Some(&[Equipment::MercyVessel as i16]), &[]),
            empty
        );
        let earned = [Equipment::MercyVessel as i16];
        assert_eq!(
            decoded_equipment(0, Some(&earned), &earned).defence,
            Some(Equipment::MercyVessel)
        );
        let later = [Equipment::FateSpindle as i16, Equipment::MirrorAegis as i16];
        let chosen = decoded_equipment(xp_for(8), Some(&later), &[]);
        assert_eq!(chosen.attack, Some(Equipment::FateSpindle));
        assert_eq!(chosen.defence, Some(Equipment::MirrorAegis));
    }

    async fn equipment_game() -> Option<(crate::platform::Database, Platform)> {
        let db = crate::platform::tests::database().await?;
        db.init_audio_briefings().await.unwrap();
        let (s, _) = crate::platform::tests::platform_on(db.clone());
        Some((db, s))
    }

    async fn equipment_member(s: &Platform, user: &str, xp: u32) {
        sqlx::query(
            "INSERT INTO users(id,email,subscription_status) VALUES($1,$1||'@example.test','none')",
        )
        .bind(user)
        .execute(&s.db.pool)
        .await
        .unwrap();
        let birth = Birth {
            owner: user.into(),
            date: "1990-05-01".into(),
            time: Some("08:30".into()),
            place: "Warsaw".into(),
            latitude: 52.23,
            longitude: 21.01,
            moment: 641543400,
            method: "explicit storage fixture".into(),
            locked_at: 100,
        };
        begin(s, user, &birth).await.unwrap();
        let cached: Sky = serde_json::from_value(serde_json::json!({
            "at": Utc::now().timestamp(), "hash": "explicit-storage-fixture", "influences": [],
            "others": [], "transit_revision": 1, "transits": [], "lunar": null,
        }))
        .unwrap();
        sqlx::query("UPDATE arcana_profiles SET xp=$2,trained=TRUE,sky=$3 WHERE user_id=$1")
            .bind(user)
            .bind(i32::try_from(xp).unwrap())
            .bind(rmp_serde::to_vec_named(&cached).unwrap())
            .execute(&s.db.pool)
            .await
            .unwrap();
    }

    async fn equipment_profile(s: &Platform, user: &str) -> Profile {
        home(s, user, Utc::now().date_naive())
            .await
            .unwrap()
            .unwrap()
            .profile
    }

    async fn equipment_saved(s: &Platform, user: &str) -> Saved {
        match load(s, user, Kind::Journey).await.unwrap().unwrap() {
            Loaded::Run(saved) => *saved,
            Loaded::Retired => panic!("a supported test run was retired"),
        }
    }

    async fn equipment_http(
        s: &Platform,
        method: &str,
        user: &str,
        path: &str,
        body: serde_json::Value,
    ) -> (axum::http::StatusCode, serde_json::Value) {
        let bearer = format!(
            "Bearer {}",
            s.core
                .auth
                .issue_session(user, "fixture@example.test")
                .unwrap()
        );
        crate::platform::tests::call(
            &crate::platform::router(s.clone()),
            method,
            path,
            ("authorization", &bearer),
            body,
        )
        .await
    }

    async fn equipment_road(s: &Platform, user: &str) -> Run {
        let sky = serde_json::from_value(serde_json::json!({
            "at": 100, "hash": "explicit-storage-fixture", "influences": [], "others": [],
            "transit_revision": 1, "transits": [], "lunar": null,
        }))
        .unwrap();
        Run::living_journey(equipment_profile(s, user).await.kit(), 1, sky, 42)
    }

    #[tokio::test]
    async fn equipment_migration_validation_and_account_isolation_preserve_existing_members() {
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "keeper", xp_for(8)).await;
        equipment_member(&s, "visitor", 0).await;
        let before = equipment_profile(&s, "keeper").await;
        // A preceding production database has every old Arcana table but
        // no equipment table. Bootstrap adds it without rewriting profiles.
        sqlx::query("DROP TABLE arcana_equipment")
            .execute(&db.pool)
            .await
            .unwrap();
        db.init_audio_briefings().await.unwrap();
        db.init_audio_briefings().await.unwrap();
        let restored = equipment_profile(&s, "keeper").await;
        assert_eq!(
            (restored.avatar, restored.xp, restored.birth),
            (before.avatar, before.xp, before.birth)
        );
        assert_eq!(restored.equipment.attack, Some(Equipment::EmberWand));
        assert!(restored.unlocked_equipment.is_empty());

        let chosen = equipment::Loadout {
            attack: Some(Equipment::FateSpindle),
            defence: Some(Equipment::MirrorAegis),
        };
        assert!(matches!(
            equip_with_equipment(&s, "keeper", &[Charm::RootStone], Some(chosen))
                .await
                .unwrap(),
            LoadoutResult::Saved
        ));
        let kept = equipment_profile(&s, "keeper").await;
        assert_eq!(kept.equipment, chosen);
        assert_eq!(kept.loadout, [Charm::RootStone]);
        if std::env::var("ARCANA_EXPORT_CONTRACT").as_deref() == Ok("1") {
            let (status, hub) =
                equipment_http(&s, "GET", "keeper", "/api/arcana", serde_json::Value::Null).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{hub}");
            std::fs::write(
                "/private/tmp/arcana-living-contract-hub.json",
                serde_json::to_vec_pretty(&hub).unwrap(),
            )
            .unwrap();
        }
        assert_eq!(
            equipment_profile(&s, "visitor").await.equipment.attack,
            Some(Equipment::EmberWand)
        );
        assert!(matches!(
            equip_with_equipment(&s, "visitor", &[], Some(chosen))
                .await
                .unwrap(),
            LoadoutResult::InvalidEquipment
        ));
        let wrong_slot = equipment::Loadout {
            attack: Some(Equipment::MirrorAegis),
            defence: None,
        };
        assert!(matches!(
            equip_with_equipment(&s, "keeper", &[], Some(wrong_slot))
                .await
                .unwrap(),
            LoadoutResult::InvalidEquipment
        ));
        let unearned = equipment::Loadout {
            attack: None,
            defence: Some(Equipment::MercyVessel),
        };
        assert!(matches!(
            equip_with_equipment(&s, "keeper", &[], Some(unearned))
                .await
                .unwrap(),
            LoadoutResult::InvalidEquipment
        ));
        // Invalid gear never partially saves the accompanying charm change.
        assert_eq!(
            equipment_profile(&s, "keeper").await.loadout,
            [Charm::RootStone]
        );
        assert_eq!(equipment_profile(&s, "keeper").await.equipment, chosen);
        // An older client can change charms without erasing equipment.
        assert!(matches!(
            equip(&s, "keeper", &[]).await.unwrap(),
            LoadoutResult::Saved
        ));
        assert_eq!(equipment_profile(&s, "keeper").await.equipment, chosen);
        let empty = equipment::Loadout::default();
        assert!(matches!(
            equip_with_equipment(&s, "keeper", &[], Some(empty))
                .await
                .unwrap(),
            LoadoutResult::Saved
        ));
        assert_eq!(equipment_profile(&s, "keeper").await.equipment, empty);
        // No other account's unlock or selection is ever consulted.
        assert!(
            equipment_profile(&s, "visitor")
                .await
                .unlocked_equipment
                .is_empty()
        );
        crate::platform::tests::drop_database(db).await;
    }

    #[tokio::test]
    async fn equipment_change_and_journey_start_take_one_account_lock_and_freeze_the_winner() {
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "runner", xp_for(8)).await;
        equipment_member(&s, "old-client", xp_for(8)).await;
        let new_gear = equipment::Loadout {
            attack: Some(Equipment::FateSpindle),
            defence: Some(Equipment::MirrorAegis),
        };
        let road = equipment_road(&s, "runner").await;
        let (started, equipped) = tokio::join!(
            start(&s, "runner", Kind::Journey, "frozen-road", &road, None),
            equip_with_equipment(&s, "runner", &[], Some(new_gear)),
        );
        let started = started.unwrap().unwrap();
        match equipped.unwrap() {
            LoadoutResult::Saved => assert_eq!(started.kit.equipment, new_gear),
            LoadoutResult::Active => {
                assert_eq!(started.kit.equipment.attack, Some(Equipment::EmberWand))
            }
            _ => panic!("the lock allowed an invalid intermediate state"),
        }
        assert_eq!(
            equipment_saved(&s, "runner").await.run.kit.equipment,
            started.kit.equipment
        );
        assert_eq!(
            equipment_profile(&s, "runner").await.equipment,
            started.kit.equipment
        );
        assert!(matches!(
            equip_with_equipment(&s, "runner", &[], Some(equipment::Loadout::default()))
                .await
                .unwrap(),
            LoadoutResult::Active
        ));
        assert_eq!(
            equipment_saved(&s, "runner").await.run.kit.equipment,
            started.kit.equipment
        );

        // An old client's new revision-four road still uses its old rules.
        assert!(matches!(
            equip_with_equipment(&s, "old-client", &[], Some(new_gear))
                .await
                .unwrap(),
            LoadoutResult::Saved
        ));
        let mut old = equipment_road(&s, "old-client").await;
        old.content_revision = 4;
        old.kit.equipment = equipment::Loadout::default();
        let old = start(&s, "old-client", Kind::Journey, "legacy-road", &old, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(old.kit.equipment, equipment::Loadout::default());
        // Starting another mode never imports Journey equipment.
        let mut gate = old.clone();
        gate.kind = Kind::Gate;
        gate.content_revision = 5;
        let gate = start(&s, "old-client", Kind::Gate, "gate-road", &gate, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(gate.kit.equipment, equipment::Loadout::default());
        crate::platform::tests::drop_database(db).await;
    }

    #[tokio::test]
    async fn a_trial_reward_and_equipment_unlock_commit_once_together_but_new_roads_can_earn_again()
    {
        use crate::platform::arcana::{road::Stage, trials::Trial};
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "learner", 0).await;
        equipment_member(&s, "observer", 0).await;
        assert!(matches!(
            equip_with_equipment(&s, "learner", &[], Some(equipment::Loadout::default()))
                .await
                .unwrap(),
            LoadoutResult::Saved
        ));
        let mut replaces: Option<String> = None;
        for (index, expected_xp) in [(0, 8), (1, 16)] {
            let id = format!("learning-road-{index}");
            let mut road = equipment_road(&s, "learner").await;
            road.step = 9;
            road.stage = Stage::Trial(Trial::new(0));
            start(
                &s,
                "learner",
                Kind::Journey,
                &id,
                &road,
                replaces.as_deref(),
            )
            .await
            .unwrap()
            .unwrap();
            for choice in [1, 2] {
                let saved = equipment_saved(&s, "learner").await;
                let mut next = saved.run.clone();
                let step = next.choose(choice).unwrap();
                assert!(step.rewards.is_empty() && step.unlock.is_none());
                assert!(
                    save(&s, "learner", &saved, &next, &[choice], &step, &id)
                        .await
                        .unwrap()
                        .is_some()
                );
            }
            let saved = equipment_saved(&s, "learner").await;
            let mut next = saved.run.clone();
            let step = next.choose(2).unwrap();
            assert_eq!(step.rewards.len(), 1);
            assert_eq!(step.rewards[0].node, saved.run.step);
            assert_eq!(step.rewards[0].xp, 8);
            assert_eq!(step.unlock, Some(Equipment::MercyVessel));
            // Two simultaneous requests from one revision can neither pay
            // twice nor unlock without moving the associated run.
            let (a, b) = tokio::join!(
                save(&s, "learner", &saved, &next, &[2], &step, &id),
                save(&s, "learner", &saved, &next, &[2], &step, &id),
            );
            assert_eq!(
                usize::from(a.unwrap().is_some()) + usize::from(b.unwrap().is_some()),
                1
            );
            assert!(
                save(&s, "learner", &saved, &next, &[2], &step, &id)
                    .await
                    .unwrap()
                    .is_none()
            );
            let profile = equipment_profile(&s, "learner").await;
            assert_eq!(profile.xp, expected_xp);
            assert_eq!(profile.unlocked_equipment, [Equipment::MercyVessel as i16]);
            assert!(
                equipment_profile(&s, "observer")
                    .await
                    .unlocked_equipment
                    .is_empty()
            );
            assert_eq!(equipment_profile(&s, "observer").await.xp, 0);
            let paid: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM arcana_rewards WHERE user_id='learner' AND run_id=$1",
            )
            .bind(&id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
            assert_eq!(paid, 1);
            let saved = equipment_saved(&s, "learner").await;
            let mut ended = saved.run.clone();
            ended.leave().unwrap();
            assert!(
                save(&s, "learner", &saved, &ended, &[99], &Step::default(), &id)
                    .await
                    .unwrap()
                    .is_some()
            );
            replaces = Some(id);
        }
        let earned = equipment::Loadout {
            attack: None,
            defence: Some(Equipment::MercyVessel),
        };
        assert!(matches!(
            equip_with_equipment(&s, "learner", &[], Some(earned))
                .await
                .unwrap(),
            LoadoutResult::Saved
        ));
        assert_eq!(equipment_profile(&s, "learner").await.equipment, earned);
        assert!(matches!(
            equip_with_equipment(&s, "observer", &[], Some(earned))
                .await
                .unwrap(),
            LoadoutResult::InvalidEquipment
        ));
        crate::platform::tests::drop_database(db).await;
    }

    #[tokio::test]
    async fn tactical_http_retries_land_once_and_cannot_touch_another_accounts_run() {
        use crate::platform::arcana::road::Stage;
        use axum::http::StatusCode;
        use serde_json::json;
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "fighter", 0).await;
        equipment_member(&s, "visitor", 0).await;
        let mut road = equipment_road(&s, "fighter").await;
        for _ in 0..10 {
            if matches!(road.stage, Stage::Fight(_)) {
                break;
            }
            road.choose(0).unwrap();
        }
        let Stage::Fight(fight) = &mut road.stage else {
            panic!("the first short fight is reachable")
        };
        fight.foe.hp = 60;
        fight.foe.max_hp = 60;
        fight.hp = 100;
        fight.max_hp = 100;
        start(
            &s,
            "fighter",
            Kind::Journey,
            "tactical-http-road",
            &road,
            None,
        )
        .await
        .unwrap()
        .unwrap();
        let path = "/api/arcana/runs/journey/act";
        let request = json!({"revision": 0, "tactic": "fireball"});
        let (a, b) = tokio::join!(
            equipment_http(&s, "POST", "fighter", path, request.clone()),
            equipment_http(&s, "POST", "fighter", path, request.clone()),
        );
        let answers = [a, b];
        assert!(answers.iter().any(|answer| answer.0 == StatusCode::OK));
        if std::env::var("ARCANA_EXPORT_CONTRACT").as_deref() == Ok("1") {
            let answer = &answers
                .iter()
                .find(|(status, body)| *status == StatusCode::OK && body["replayed"] != true)
                .unwrap()
                .1;
            assert!(
                answer["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|event| event["effect"]["id"] == "fireball")
            );
            std::fs::write(
                "/private/tmp/arcana-living-contract-http-act.json",
                serde_json::to_vec_pretty(answer).unwrap(),
            )
            .unwrap();
        }
        for (status, answer) in &answers {
            if *status == StatusCode::OK {
                assert_eq!(answer["run"]["revision"], 1);
            } else {
                // If both requests read revision zero, the loser is a stale
                // write. Retrying it below returns the committed answer.
                assert_eq!(*status, StatusCode::CONFLICT, "{answer}");
                assert_eq!(answer["code"], "STALE");
            }
        }
        assert_eq!(
            answers
                .iter()
                .filter(|(status, body)| *status == StatusCode::OK && body["replayed"] != true)
                .count(),
            1
        );
        let authoritative = equipment_saved(&s, "fighter").await;
        assert_eq!(authoritative.revision, 1);
        assert_eq!(equipment_profile(&s, "fighter").await.xp, 0);
        let (status, replay) = equipment_http(&s, "POST", "fighter", path, request).await;
        assert_eq!(status, StatusCode::OK, "{replay}");
        assert_eq!(replay["replayed"], true);
        assert_eq!(replay["events"], json!([]));
        assert_eq!(replay["rewards"], json!([]));
        assert_eq!(equipment_saved(&s, "fighter").await.run, authoritative.run);
        let (status, stale) = equipment_http(
            &s,
            "POST",
            "fighter",
            path,
            json!({"revision":0,"tactic":"guard"}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{stale}");
        assert_eq!(stale["code"], "STALE");
        let (status, stranger) = equipment_http(
            &s,
            "POST",
            "visitor",
            path,
            json!({"revision":1,"tactic":"strike"}),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{stranger}");
        assert_eq!(stranger["code"], "NO_RUN");
        assert_eq!(equipment_saved(&s, "fighter").await.run, authoritative.run);
        assert_eq!(equipment_profile(&s, "visitor").await.xp, 0);
        crate::platform::tests::drop_database(db).await;
    }
    #[tokio::test]
    async fn starlit_http_responses_survive_reload_and_a_retried_interception() {
        use axum::http::StatusCode;
        use serde_json::json;
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        let user = "starlit-traveller";
        equipment_member(&s, user, 0).await;
        let (status, opened) = equipment_http(
            &s,
            "POST",
            user,
            "/api/arcana/adventures?moonwater=true&starlit=true",
            json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"arcana","chapter":1}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{opened}");
        let run = &opened["run"];
        assert_eq!(run["contentRevision"], 9);
        assert_eq!(run["road"].as_array().unwrap().len(), 12);
        assert_eq!(run["arena"]["respond"], true);
        let request = json!({"runId":run["id"], "revision":0, "weave":"pulse.catch"});
        let path = "/api/arcana/runs/journey/act";
        let (status, first) = equipment_http(&s, "POST", user, path, request.clone()).await;
        assert_eq!(status, StatusCode::OK, "{first}");
        assert_eq!(first["run"]["arena"]["respond"], false);
        let (status, replay) = equipment_http(&s, "POST", user, path, request).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(replay["replayed"], true);
        assert_eq!(replay["run"], first["run"]);
        let saved = equipment_saved(&s, user).await;
        assert_eq!(saved.revision, 1);
        assert_eq!(
            view::run(&saved.run, &saved.id, saved.revision),
            first["run"]
        );
        assert_eq!(saved.run.arena_view().unwrap()["respond"], false);
        crate::platform::tests::drop_database(db).await;
    }

    async fn campaign_fixture(s: &Platform, user: &str, path: JourneyPath, chapter: u8) -> Run {
        let sky = equipment_profile(s, user).await.sky.unwrap();
        Run::tarot_journey(
            equipment_profile(s, user).await.kit(),
            chapter,
            sky,
            42,
            path,
        )
    }

    async fn campaign_guardian_fixture(
        s: &Platform,
        user: &str,
        path: JourneyPath,
        chapter: u8,
    ) -> Run {
        use crate::platform::arcana::road::Stage;
        let mut run = campaign_fixture(s, user, path, chapter).await;
        let guardian = run
            .places()
            .iter()
            .position(|(place, _)| *place == "guardian")
            .unwrap() as u8;
        for _ in 0..50 {
            if run.step == guardian && matches!(run.stage, Stage::Fight(_)) {
                run.xp = 0;
                return run;
            }
            match &mut run.stage {
                Stage::Fight(fight) => {
                    fight.foe.hp = 1;
                    fight.foe.block = 0;
                    fight.hp = 40;
                    run.play(Some(rules::Card::Strike)).unwrap();
                }
                Stage::CampaignTrial(_) => {
                    run.choose(3).unwrap();
                }
                Stage::Forge => {
                    let count = crate::platform::arcana::gifts::choices(&run.kit).len();
                    run.choose(count as u8).unwrap();
                }
                _ => {
                    run.choose(0).unwrap();
                }
            }
        }
        panic!("campaign guardian is reachable");
    }

    #[tokio::test]
    async fn campaign_checkpoints_and_equipment_commit_once_and_stay_account_and_path_scoped() {
        use crate::platform::arcana::road::Stage;
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "walker", 0).await;
        equipment_member(&s, "watcher", 0).await;
        let mut previous = None;
        let mut expected_xp = 0;
        let mut expected_unlocked = Vec::new();
        let mut tree_next = 1;
        let mut workshop_next = 1;
        for (index, (path, chapter)) in [
            (JourneyPath::Kabbalah, 1),
            (JourneyPath::Kybalion, 1),
            (JourneyPath::Kabbalah, 2),
            (JourneyPath::Kybalion, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("campaign-checkpoint-{index}");
            let mut run = campaign_guardian_fixture(&s, "walker", path, chapter).await;
            let Stage::Fight(fight) = &mut run.stage else {
                panic!()
            };
            fight.foe.hp = 1;
            fight.foe.block = 0;
            fight.hp = 40;
            start(&s, "walker", Kind::Journey, &id, &run, previous.as_deref())
                .await
                .unwrap()
                .unwrap();
            let saved = equipment_saved(&s, "walker").await;
            let mut ended = saved.run.clone();
            let step = ended.play(Some(rules::Card::Strike)).unwrap();
            assert_eq!(ended.outcome, Some(Outcome::Won));
            let earned: u32 = step.rewards.iter().map(|reward| reward.xp).sum();
            expected_xp += earned;
            if let Some(item) = step.unlock
                && !expected_unlocked.contains(&(item as i16))
            {
                expected_unlocked.push(item as i16);
                expected_unlocked.sort();
            }
            let (a, b) = tokio::join!(
                save(&s, "walker", &saved, &ended, &[0, 0], &step, &id),
                save(&s, "walker", &saved, &ended, &[0, 0], &step, &id)
            );
            assert_eq!(
                usize::from(a.unwrap().is_some()) + usize::from(b.unwrap().is_some()),
                1
            );
            assert!(
                save(&s, "walker", &saved, &ended, &[0, 0], &step, &id)
                    .await
                    .unwrap()
                    .is_none()
            );
            match path {
                JourneyPath::Kabbalah => tree_next = tree_next.max(chapter + 1),
                JourneyPath::Kybalion => workshop_next = workshop_next.max(chapter + 1),
                _ => unreachable!(),
            };
            let profile = equipment_profile(&s, "walker").await;
            assert_eq!(profile.xp, expected_xp);
            assert_eq!(profile.unlocked_equipment, expected_unlocked);
            assert_eq!(
                profile.chapter, 1,
                "Tree and Workshop wins never advance the Arcana road"
            );
            assert_eq!(campaign_next(&profile, JourneyPath::Kabbalah), tree_next);
            assert_eq!(
                campaign_next(&profile, JourneyPath::Kybalion),
                workshop_next
            );
            assert_eq!(campaign_next(&profile, JourneyPath::Arcana), 1);
            let watcher = equipment_profile(&s, "watcher").await;
            assert_eq!(watcher.xp, 0);
            assert!(watcher.unlocked_equipment.is_empty());
            assert!(watcher.checkpoints.is_empty());
            let rows: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM arcana_rewards WHERE user_id='walker' AND run_id=$1",
            )
            .bind(&id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
            assert_eq!(rows as usize, step.rewards.len());
            previous = Some(id);
        }
        let (status, hub) =
            equipment_http(&s, "GET", "walker", "/api/arcana", serde_json::Value::Null).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{hub}");
        if std::env::var_os("ARCANA_EXPORT_CONTRACT").is_some() {
            std::fs::write(
                "/private/tmp/arcana-tarot-contract-hub.json",
                serde_json::to_vec_pretty(&hub).unwrap(),
            )
            .unwrap();
        }
        crate::platform::tests::drop_database(db).await;
    }

    #[tokio::test]
    async fn campaign_tarot_learning_is_frozen_at_start_until_the_next_journey() {
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "learner", 0).await;
        let run = campaign_fixture(&s, "learner", JourneyPath::Kabbalah, 1).await;
        let first = start(&s, "learner", Kind::Journey, "frozen-cards", &run, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.kit.tarot.len(), 8);
        assert!(!first.kit.tarot.contains(&Tarot::World));
        sqlx::query("UPDATE arcana_profiles SET xp=$2 WHERE user_id=$1")
            .bind("learner")
            .bind(xp_for(8) as i32)
            .execute(&db.pool)
            .await
            .unwrap();
        let saved = equipment_saved(&s, "learner").await;
        assert_eq!(saved.run.kit.tarot, first.kit.tarot);
        let mut left = saved.run.clone();
        left.leave().unwrap();
        save(
            &s,
            "learner",
            &saved,
            &left,
            &[3, 0],
            &Step::default(),
            "frozen-cards",
        )
        .await
        .unwrap()
        .unwrap();
        let next = campaign_fixture(&s, "learner", JourneyPath::Kybalion, 1).await;
        let next = start(
            &s,
            "learner",
            Kind::Journey,
            "learned-cards",
            &next,
            Some("frozen-cards"),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(next.kit.tarot, Tarot::ALL);
        assert!(next.kit.tarot.contains(&Tarot::World));
        crate::platform::tests::drop_database(db).await;
    }

    #[tokio::test]
    async fn campaign_http_switch_requires_leaving_the_named_run_and_locked_chapters_stay_closed() {
        use axum::http::StatusCode;
        use serde_json::json;
        let Some((db, s)) = equipment_game().await else {
            return;
        };
        equipment_member(&s, "traveller", 0).await;
        let request = json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"kabbalah","chapter":1});
        let (status, opened) = equipment_http(
            &s,
            "POST",
            "traveller",
            "/api/arcana/adventures",
            request.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{opened}");
        let id = opened["run"]["id"].as_str().unwrap().to_owned();
        assert_eq!(opened["run"]["journeyPath"], "kabbalah");
        let (status, blocked) = equipment_http(
            &s,
            "POST",
            "traveller",
            "/api/arcana/adventures",
            json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"kybalion"}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(blocked["code"], "RUN_ACTIVE");
        let (status, wrong) = equipment_http(
            &s,
            "POST",
            "traveller",
            "/api/arcana/runs/journey/abandon",
            json!({"revision":0,"runId":"another-road"}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(wrong["code"], "STALE");
        assert!(equipment_saved(&s, "traveller").await.run.outcome.is_none());
        let (status, left) = equipment_http(
            &s,
            "POST",
            "traveller",
            "/api/arcana/runs/journey/abandon",
            json!({"revision":0,"runId":id}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{left}");
        let (status,locked)=equipment_http(&s,"POST","traveller","/api/arcana/adventures",json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"kybalion","chapter":2})).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(locked["code"], "CHAPTER_LOCKED");
        let (status,second)=equipment_http(&s,"POST","traveller","/api/arcana/adventures",json!({"kind":"journey","experience":"tarotJourneys","journeyPath":"kybalion","chapter":1})).await;
        assert_eq!(status, StatusCode::OK, "{second}");
        assert_ne!(second["run"]["id"], id);
        let (status, late) = equipment_http(
            &s,
            "POST",
            "traveller",
            "/api/arcana/runs/journey/abandon",
            json!({"revision":0,"runId":id}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(late["code"], "STALE");
        assert!(equipment_saved(&s, "traveller").await.run.outcome.is_none());
        let act_path = "/api/arcana/runs/journey/act";
        let current_id = second["run"]["id"].as_str().unwrap();
        let before = equipment_saved(&s, "traveller").await;
        let (status, old_action) = equipment_http(
            &s,
            "POST",
            "traveller",
            act_path,
            json!({"revision":0,"choice":0,"runId":id}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{old_action}");
        assert_eq!(old_action["code"], "STALE");
        let after = equipment_saved(&s, "traveller").await;
        assert_eq!(after.revision, before.revision);
        assert_eq!(after.run, before.run);
        let (status, opening) = equipment_http(
            &s,
            "POST",
            "traveller",
            act_path,
            json!({"revision":0,"choice":0,"runId":current_id}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{opening}");
        let (status, gift) = equipment_http(
            &s,
            "POST",
            "traveller",
            act_path,
            json!({"revision":1,"choice":0,"runId":current_id}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{gift}");
        assert_eq!(gift["run"]["stage"], "fight");
        let (status, action) = equipment_http(
            &s,
            "POST",
            "traveller",
            act_path,
            json!({"revision":2,"tactic":"tarot-magician","runId":current_id}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{action}");
        assert!(
            action["events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|event| event["effect"]["id"] == "tarot-magician")
        );
        if std::env::var_os("ARCANA_EXPORT_CONTRACT").is_some() {
            std::fs::write(
                "/private/tmp/arcana-tarot-contract-starter-fight.json",
                serde_json::to_vec_pretty(&gift["run"]).unwrap(),
            )
            .unwrap();
            std::fs::write(
                "/private/tmp/arcana-tarot-contract-http-act.json",
                serde_json::to_vec_pretty(&action).unwrap(),
            )
            .unwrap();
        }
        crate::platform::tests::drop_database(db).await;
    }
}
