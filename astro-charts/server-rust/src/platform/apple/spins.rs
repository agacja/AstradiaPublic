//! Server-owned Crystal Ball. This wallet is independent of the client
//! backup, campaign, memberships and original nine StoreKit editions.
//! Lock the wallet before reading or spending any pack. A receipt retry,
//! another device and an Apple notification all use this same lock.
use super::{APP, Error, Platform, Result, Transaction, Trust, account_named, account_token};
use crate::security::strict;
use axum::{Extension, Json, extract::State, http::HeaderMap};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, Row};
use std::sync::Arc;
use uuid::Uuid;

type Tx<'a> = sqlx::Transaction<'a, Postgres>;

pub(in crate::platform) const SPIN_TABLES: &str = "
CREATE TABLE IF NOT EXISTS arcana_light (
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    environment TEXT NOT NULL CHECK(environment IN ('Production','Sandbox')),
    revision BIGINT NOT NULL DEFAULT 0 CHECK(revision >= 0),
    visited DATE,
    free BIGINT NOT NULL DEFAULT 0 CHECK(free >= 0),
    dust BIGINT NOT NULL DEFAULT 0 CHECK(dust >= 0),
    crowns BIGINT NOT NULL DEFAULT 0 CHECK(crowns >= 0),
    draws BIGINT NOT NULL DEFAULT 0 CHECK(draws >= 0),
    since_crown SMALLINT NOT NULL DEFAULT 0 CHECK(since_crown BETWEEN 0 AND 7),
    owned TEXT[] NOT NULL DEFAULT '{}',
    last TEXT,
    PRIMARY KEY (user_id, environment)
);
CREATE TABLE IF NOT EXISTS apple_light_packs (
    environment TEXT NOT NULL,
    transaction_id VARCHAR(64) NOT NULL,
    user_id VARCHAR(64) NOT NULL,
    product_id TEXT NOT NULL,
    granted SMALLINT NOT NULL CHECK(granted > 0),
    remaining SMALLINT NOT NULL CHECK(remaining BETWEEN 0 AND granted),
    withheld SMALLINT NOT NULL CHECK(withheld BETWEEN 0 AND granted),
    purchased_at TIMESTAMPTZ NOT NULL,
    signed_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    PRIMARY KEY (environment, transaction_id),
    FOREIGN KEY(user_id, environment) REFERENCES arcana_light(user_id, environment) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS apple_light_active ON apple_light_packs
    (user_id, environment, purchased_at, transaction_id)
    WHERE remaining > withheld";

// One row per earned activation. A deferred claim can survive midnight,
// while the primary key caps each day's two activities at two each. The
// environments share gameplay but may never spend each other's balances.
pub(in crate::platform) const SPIN_PROGRESS: &str = "
ALTER TABLE arcana_light ADD COLUMN IF NOT EXISTS visions TEXT[] NOT NULL DEFAULT '{}';
UPDATE arcana_light SET visions = ARRAY[last] WHERE last IS NOT NULL AND cardinality(visions) = 0;
CREATE TABLE IF NOT EXISTS arcana_light_earned (
    user_id VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    day DATE NOT NULL,
    kind SMALLINT NOT NULL CHECK(kind IN (0,3)),
    slot SMALLINT NOT NULL CHECK(slot IN (1,2)),
    production BOOLEAN NOT NULL DEFAULT FALSE,
    sandbox BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (user_id, day, kind, slot)
)";

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
pub(super) enum Environment {
    Sandbox,
    Production,
}
impl Environment {
    fn name(self) -> &'static str {
        match self {
            Self::Production => "Production",
            Self::Sandbox => "Sandbox",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Visit {
    environment: Environment,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "lowercase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum Request {
    Buy {
        account_id: String,
        environment: Environment,
        signed_transaction: String,
    },
    Spin {
        account_id: String,
        environment: Environment,
        revision: i64,
    },
    Redeem {
        account_id: String,
        environment: Environment,
        revision: i64,
        prize: String,
    },
}

struct Wallet {
    account: String,
    env: Environment,
    revision: i64,
    visited: Option<NaiveDate>,
    free: i64,
    dust: i64,
    crowns: i64,
    draws: i64,
    since: i16,
    owned: Vec<String>,
    last: Option<String>,
    visions: Vec<String>,
}

const SYMBOLS: [(&str, i64); 8] = [
    ("wolf", 4),
    ("moth", 4),
    ("garden", 5),
    ("chains", 5),
    ("reflection", 6),
    ("flame", 6),
    ("crown", 8),
    ("storm", 8),
];

impl Wallet {
    async fn lock(tx: &mut Tx<'_>, account: &str, env: Environment) -> Result<Self> {
        sqlx::query(
            "INSERT INTO arcana_light (user_id,environment)
            SELECT id,$2 FROM users WHERE id=$1 ON CONFLICT DO NOTHING",
        )
        .bind(account)
        .bind(env.name())
        .execute(&mut **tx)
        .await?;
        let row = sqlx::query(
            "SELECT revision,visited,free,dust,crowns,draws,since_crown,owned,last,visions
            FROM arcana_light WHERE user_id=$1 AND environment=$2 FOR UPDATE",
        )
        .bind(account)
        .bind(env.name())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Error::Unauthorized)?;
        Ok(Self {
            account: account.to_owned(),
            env,
            revision: row.try_get("revision")?,
            visited: row.try_get("visited")?,
            free: row.try_get("free")?,
            dust: row.try_get("dust")?,
            crowns: row.try_get("crowns")?,
            draws: row.try_get("draws")?,
            since: row.try_get("since_crown")?,
            owned: row.try_get("owned")?,
            last: row.try_get("last")?,
            visions: row.try_get("visions")?,
        })
    }

    /// Deliver only once under the same row lock as purchases and spends.
    /// A concurrent settlement stays unclaimed until the next refresh.
    async fn claim(&mut self, tx: &mut Tx<'_>) -> Result<i64> {
        let changed = sqlx::query(match self.env {
            Environment::Production => {
                "UPDATE arcana_light_earned SET production=TRUE WHERE user_id=$1 AND NOT production"
            }
            Environment::Sandbox => {
                "UPDATE arcana_light_earned SET sandbox=TRUE WHERE user_id=$1 AND NOT sandbox"
            }
        })
        .bind(&self.account)
        .execute(&mut **tx)
        .await?
        .rows_affected();
        let delta = i64::try_from(changed).map_err(|_| Error::Unavailable)?;
        self.free += delta;
        Ok(delta)
    }

    fn visit(&mut self, day: NaiveDate) -> bool {
        if self.visited.is_some_and(|latest| latest >= day) {
            return false;
        }
        self.visited = Some(day);
        self.free += 2;
        true
    }

    // Spend earned light first. Keep each purchased balance separate, so
    // refunds never take free light or charges from another transaction.
    async fn spend(&mut self, tx: &mut Tx<'_>) -> Result<bool> {
        if self.free > 0 {
            self.free -= 1;
            return Ok(true);
        }
        let result = sqlx::query(
            "UPDATE apple_light_packs SET remaining=remaining-1
            WHERE environment=$2 AND user_id=$1 AND remaining>withheld
            AND transaction_id=(SELECT transaction_id FROM apple_light_packs
                WHERE user_id=$1 AND environment=$2 AND remaining>withheld
                ORDER BY purchased_at,transaction_id LIMIT 1)",
        )
        .bind(&self.account)
        .bind(self.env.name())
        .execute(&mut **tx)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    fn reveal(&mut self, random_byte: u8) {
        // A byte divides evenly by eight. The guaranteed reveal replaces
        // the random result. Milestone crowns never reset this counter.
        let index = if self.since == 7 {
            6
        } else {
            usize::from(random_byte & 7)
        };
        let (symbol, amount) = SYMBOLS[index];
        if !self.visions.iter().any(|id| id == symbol) {
            self.visions.push(symbol.to_owned());
        }
        self.last = Some(symbol.to_owned());
        self.draws += 1;
        self.dust += amount;
        if symbol == "crown" {
            self.crowns += 1;
            self.since = 0;
        } else {
            self.since += 1;
        }
        match self.draws % 10 {
            3 => self.dust += 10,
            6 => self.dust += 15,
            0 => self.crowns += 1,
            _ => {}
        }
    }

    fn redeem(&mut self, prize: String) -> Result<bool> {
        let (dust, crowns) = match prize.as_str() {
            "tide" | "eclipse" | "ember" => (60, 0),
            "opal" | "nova" | "umbra" => (0, 3),
            "vision" => (12, 0),
            _ => return Err(Error::Invalid),
        };
        if self.dust < dust || self.crowns < crowns || self.owned.contains(&prize) {
            return Ok(false);
        }
        self.dust -= dust;
        self.crowns -= crowns;
        if prize == "vision" {
            self.free += 1;
        } else {
            self.owned.push(prize);
        }
        Ok(true)
    }

    async fn save(&mut self, tx: &mut Tx<'_>) -> Result<()> {
        self.revision += 1;
        sqlx::query(
            "UPDATE arcana_light SET revision=$3,visited=$4,free=$5,dust=$6,
            crowns=$7,draws=$8,since_crown=$9,owned=$10,last=$11,visions=$12
            WHERE user_id=$1 AND environment=$2",
        )
        .bind(&self.account)
        .bind(self.env.name())
        .bind(self.revision)
        .bind(self.visited)
        .bind(self.free)
        .bind(self.dust)
        .bind(self.crowns)
        .bind(self.draws)
        .bind(self.since)
        .bind(&self.owned)
        .bind(&self.last)
        .bind(&self.visions)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn reply(
        &self,
        mut tx: Tx<'_>,
        applied: Option<bool>,
        earned: i64,
    ) -> Result<Json<Value>> {
        let (paid, journey, duel): (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT COALESCE(SUM(remaining-withheld),0) FROM apple_light_packs
                     WHERE user_id=$1 AND environment=$2 AND remaining>withheld),
                    COUNT(*) FILTER(WHERE kind=0), COUNT(*) FILTER(WHERE kind=3)
             FROM arcana_light_earned WHERE user_id=$1 AND day=(now() AT TIME ZONE 'UTC')::date
             AND CASE WHEN $2='Production' THEN production ELSE sandbox END",
        )
        .bind(&self.account)
        .bind(self.env.name())
        .fetch_one(&mut *tx)
        .await?;
        let mut reply = json!({
            "success": true, "accountId": self.account, "environment": self.env.name(),
            "revision": self.revision, "spins": self.free + paid, "freeRemaining": self.free,
            "dust": self.dust, "crowns": self.crowns, "count": self.draws,
            "sinceCrown": self.since, "owned": self.owned, "visions": self.visions,
            "journeyEarned":journey,"duelEarned":duel,"earnedNow":earned,
        });
        if let Some(last) = &self.last {
            reply["last"] = json!(last);
        }
        if let Some(applied) = applied {
            reply["applied"] = json!(applied);
        }
        tx.commit().await?;
        Ok(Json(reply))
    }
}

pub(super) async fn visit(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Query(query): strict::Query<Visit>,
) -> Result<Json<Value>> {
    let member = s.user_id(&h)?;
    let mut tx = s.db.pool.begin().await?;
    let mut wallet = Wallet::lock(&mut tx, &member, query.environment).await?;
    let earned = wallet.claim(&mut tx).await?;
    if wallet.visit(Utc::now().date_naive()) || earned > 0 {
        wallet.save(&mut tx).await?;
    }
    wallet.reply(tx, None, earned).await
}

pub(super) async fn play(
    State(s): State<Platform>,
    Extension(trust): Extension<Arc<Trust>>,
    h: HeaderMap,
    strict::Json(request): strict::Json<Request>,
) -> Result<Json<Value>> {
    let member = s.user_id(&h)?;
    let (id, env) = match &request {
        Request::Spin {
            account_id,
            environment,
            ..
        }
        | Request::Redeem {
            account_id,
            environment,
            ..
        }
        | Request::Buy {
            account_id,
            environment,
            ..
        } => (account_id, *environment),
    };
    if id != &member {
        return Err(Error::Forbidden);
    }
    // Never use a client-supplied environment, quantity or SKU to grant a pack.
    if let Request::Buy {
        signed_transaction, ..
    } = request
    {
        let payload = trust
            .open(&signed_transaction, Utc::now())
            .map_err(|_| Error::Invalid)?;
        let pack = pack(&payload).ok_or(Error::Invalid)?;
        if pack.env != env || pack.token != account_token(&member) {
            return Err(Error::Forbidden);
        }
        let mut tx = s.db.pool.begin().await?;
        let mut wallet = Wallet::lock(&mut tx, &member, pack.env).await?;
        let changed = wallet.purchase(&mut tx, &pack, false).await?;
        return wallet.reply(tx, Some(changed), 0).await;
    }
    let mut tx = s.db.pool.begin().await?;
    let mut wallet = Wallet::lock(&mut tx, &member, env).await?;
    let changed = match request {
        Request::Spin { revision, .. } if revision == wallet.revision => {
            if wallet.spend(&mut tx).await? {
                // A v4 UUID's first byte is entirely OS randomness; only the
                // version and variant bytes further along have fixed bits.
                wallet.reveal(Uuid::new_v4().as_bytes()[0]);
                true
            } else {
                false
            }
        }
        Request::Redeem {
            revision, prize, ..
        } if revision == wallet.revision => wallet.redeem(prize)?,
        _ => false,
    };
    if changed {
        wallet.save(&mut tx).await?;
    }
    wallet.reply(tx, Some(changed), 0).await
}

// Consumables have no subscription expiry and require an account token.
// Only the signed transaction can select a wallet or credit amount.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Consumable {
    #[serde(flatten)]
    transaction: Transaction,
    #[serde(rename = "type")]
    kind: String,
    quantity: u16,
    in_app_ownership_type: String,
    revocation_percentage: Option<i32>,
}

struct Pack {
    id: String,
    product: String,
    token: Uuid,
    env: Environment,
    amount: i16,
    purchased: DateTime<Utc>,
    signed: DateTime<Utc>,
    revoked: Option<DateTime<Utc>>,
    withheld: i16,
}

fn pack(payload: &[u8]) -> Option<Pack> {
    let c: Consumable = serde_json::from_slice(payload).ok()?;
    let t = c.transaction;
    if t.bundle_id != APP
        || c.kind != "Consumable"
        || c.quantity != 1
        || c.in_app_ownership_type != "PURCHASED"
        || t.expires_date.is_some()
        || t.transaction_id.is_empty()
        || t.transaction_id.len() > 64
        || !t.transaction_id.bytes().all(|b| b.is_ascii_alphanumeric())
        || t.purchase_date <= 0
        || t.purchase_date > t.signed_date
    {
        return None;
    }
    let amount = match t.product_id.as_str() {
        "xyz.astradia.app.arcana.light10" => 10,
        "xyz.astradia.app.arcana.light20" => 20,
        "xyz.astradia.app.arcana.light30" => 40,
        "xyz.astradia.app.arcana.light60" => 100,
        "xyz.astradia.app.arcana.light100" => 200,
        _ => return None,
    };
    let env = match t.environment.as_str() {
        "Production" => Environment::Production,
        "Sandbox" => Environment::Sandbox,
        _ => return None,
    };
    let (revoked, withheld) = match t.revocation_date {
        Some(ms) => {
            if ms < t.purchase_date || ms > t.signed_date {
                return None;
            }
            // Apple measures partial refunds in thousandths of one percent.
            // Round down in the player's favour. Never debit a different pack.
            let fraction = c.revocation_percentage.unwrap_or(100_000);
            if !(1..=100_000).contains(&fraction) {
                return None;
            }
            (
                Some(DateTime::from_timestamp_millis(ms)?),
                i16::try_from(i32::from(amount) * fraction / 100_000).ok()?,
            )
        }
        None if c.revocation_percentage.unwrap_or(0) == 0 => (None, 0),
        None => return None,
    };
    Some(Pack {
        id: t.transaction_id,
        product: t.product_id,
        token: Uuid::parse_str(t.app_account_token.as_deref()?).ok()?,
        env,
        amount,
        purchased: DateTime::from_timestamp_millis(t.purchase_date)?,
        signed: DateTime::from_timestamp_millis(t.signed_date)?,
        revoked,
        withheld,
    })
}

impl Wallet {
    /// A purchase and its refund can arrive in either order. A refund arriving
    /// first is a tombstone; a replay of the original purchase cannot restore
    /// credit. Only a newer, Apple-signed reversal restores unspent charges.
    async fn purchase(&mut self, tx: &mut Tx<'_>, p: &Pack, reversal: bool) -> Result<bool> {
        let inserted=sqlx::query("INSERT INTO apple_light_packs
                (environment,transaction_id,user_id,product_id,granted,remaining,purchased_at,signed_at,revoked_at,withheld)
                VALUES ($1,$2,$3,$4,$5,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING")
            .bind(self.env.name()).bind(&p.id).bind(&self.account).bind(&p.product)
            .bind(p.amount).bind(p.purchased).bind(p.signed).bind(p.revoked).bind(p.withheld)
            .execute(&mut **tx).await?.rows_affected()==1;
        if !inserted {
            let prior = sqlx::query(
                "SELECT signed_at, revoked_at, withheld FROM apple_light_packs
                WHERE environment=$1 AND transaction_id=$2 AND user_id=$3 AND product_id=$4",
            )
            .bind(self.env.name())
            .bind(&p.id)
            .bind(&self.account)
            .bind(&p.product)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Error::Forbidden)?;
            let signed: DateTime<Utc> = prior.try_get("signed_at")?;
            let revoked: Option<DateTime<Utc>> = prior.try_get("revoked_at")?;
            let withheld: i16 = prior.try_get("withheld")?;
            if p.signed < signed
                || (p.signed == signed && p.withheld <= withheld)
                || (revoked.is_some() && p.revoked.is_none() && !reversal)
            {
                return Ok(false);
            }
            sqlx::query(
                "UPDATE apple_light_packs SET signed_at=$3,revoked_at=$4,withheld=$5
                WHERE environment=$1 AND transaction_id=$2",
            )
            .bind(self.env.name())
            .bind(&p.id)
            .bind(p.signed)
            .bind(p.revoked)
            .bind(p.withheld)
            .execute(&mut **tx)
            .await?;
            if withheld == p.withheld {
                return Ok(false);
            }
        }
        self.save(tx).await?;
        Ok(true)
    }
}

/// Called after verifying both layers of Apple's signed notification.
/// No unauthenticated request content is used to locate the wallet.
pub(super) async fn notify(
    s: &Platform,
    kind: &str,
    data: &super::NotificationData,
    payload: &[u8],
) -> Result<&'static str> {
    let Some(p) = pack(payload) else {
        return Ok("not-a-plan");
    };
    if data.bundle_id.as_deref() != Some(APP) || data.environment.as_deref() != Some(p.env.name()) {
        return Err(Error::Invalid);
    }
    match (kind, p.revoked.is_some()) {
        ("REFUND" | "REVOKE", true) | ("REFUND_REVERSED" | "ONE_TIME_CHARGE", false) => {}
        _ => return Ok("light-unchanged"),
    }
    let mut tx = s.db.pool.begin().await?;
    let holder: Option<String> = sqlx::query_scalar(
        "SELECT user_id FROM apple_light_packs
        WHERE environment=$1 AND transaction_id=$2",
    )
    .bind(p.env.name())
    .bind(&p.id)
    .fetch_optional(&mut *tx)
    .await?;
    let member = match holder {
        Some(id) if p.token == account_token(&id) => id,
        Some(_) => return Err(Error::Forbidden),
        None => match account_named(&mut tx, p.token).await? {
            Some(id) => id,
            None => return Ok("light-unclaimed"),
        },
    };
    let mut wallet = Wallet::lock(&mut tx, &member, p.env).await?;
    let changed = wallet
        .purchase(&mut tx, &p, kind == "REFUND_REVERSED")
        .await?;
    tx.commit().await?;
    Ok(if changed {
        "light-updated"
    } else {
        "light-unchanged"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn empty() -> Wallet {
        Wallet {
            account: "alice".into(),
            env: Environment::Production,
            revision: 0,
            visited: None,
            free: 0,
            dust: 0,
            crowns: 0,
            draws: 0,
            since: 0,
            owned: vec![],
            last: None,
            visions: vec![],
        }
    }

    #[test]
    fn light_odds_cover_every_byte_equally_and_crown_is_guaranteed() {
        let mut totals = [0; 8];
        for byte in 0..=u8::MAX {
            let mut w = empty();
            w.reveal(byte);
            let slot = usize::from(byte % 8);
            assert_eq!(w.last.as_deref(), Some(SYMBOLS[slot].0));
            assert_eq!(w.dust, [4, 4, 5, 5, 6, 6, 8, 8][slot]);
            assert_eq!(w.crowns, i64::from(slot == 6));
            totals[slot] += 1;
            w.since = 7;
            w.reveal(byte);
            assert_eq!(w.last.as_deref(), Some("crown"));
            assert_eq!(w.since, 0);
        }
        assert_eq!(totals, [32; 8]);
    }

    #[test]
    fn light_milestones_repeat_and_never_erase_guarantee_or_earned_light() {
        let mut w = empty();
        let today = Utc::now().date_naive();
        assert!(w.visit(today));
        assert!(!w.visit(today));
        assert!(!w.visit(today.pred_opt().unwrap()));
        assert!(w.visit(today.succ_opt().unwrap()));
        assert_eq!(w.free, 4);
        for n in 1..=80 {
            w.reveal(0);
            let extra = 25 * (n / 10) + 10 * i64::from(n % 10 >= 3) + 15 * i64::from(n % 10 >= 6);
            assert_eq!(w.dust, 4 * n + 4 * (n / 8) + extra);
            assert_eq!(w.crowns, n / 8 + n / 10);
            assert_eq!(i64::from(w.since), n % 8);
        }
    }
}
