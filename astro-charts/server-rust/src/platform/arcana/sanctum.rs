//! Account backup for the client-played Sanctum. Nothing in this table is
//! proof of a purchase or an input to campaign, duel, XP or reward rules.
//! The client resolves concurrent changes and checks StoreKit before applying
//! cosmetic preferences. In particular, "trial" is a temporary preview.
use super::{Answer, Error, Platform};
use crate::security::strict;
use axum::{Json, extract::State, http::HeaderMap};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

pub(in crate::platform) const SANCTUM_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS arcana_sanctum (
        user_id VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
        revision BIGINT NOT NULL CHECK (revision > 0),
        state JSONB NOT NULL CHECK (jsonb_typeof(state) = 'object' AND octet_length(state::text) <= 32768),
        updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
    )";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Save {
    account_id: String,
    revision: i64,
    state: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Snapshot {
    schema: Option<u8>,
    ledger: Ledger,
    familiars: Familiars,
    chosen: Vec<String>,
    // Cosmetic preferences only. Paid balances and earned visions live
    // in the server wallet and never consult this client-owned snapshot.
    mastered: Option<Vec<String>>,
    active_vision: Option<String>,
    trial_vision: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Ledger {
    day: String,
    available: u32,
    collection: Vec<String>,
    discoveries: u32,
    choices: Vec<String>,
    last: Option<String>,
    attuned: Option<String>,
    trust: BTreeMap<String, u8>,
    victories: Vec<String>,
    trial: Option<String>,
    seals: BTreeMap<String, u8>,
    drawn: Vec<String>,
    latest_roads: Vec<String>,
    #[serde(rename = "previewReady")]
    _preview_ready: bool,
    earned_days: Option<Vec<String>>,
    earned_roads: Option<Vec<String>>,
    polish: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Familiars {
    bonds: BTreeMap<String, u8>,
    wins: Vec<String>,
}

fn day(id: &str) -> bool {
    id.len() == 10
        && NaiveDate::parse_from_str(id, "%Y-%m-%d").is_ok_and(|date| date.to_string() == id)
}

fn road(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub(super) fn relic(id: &str) -> bool {
    matches!(
        id,
        "wolf" | "moth" | "garden" | "chains" | "reflection" | "flame" | "crown" | "storm"
    )
}

fn familiar(id: &str) -> bool {
    matches!(
        id,
        "full-moon-wolf" | "new-moon-moth" | "jupiter-stag" | "venus-dove" | "saturn-tortoise"
    )
}

fn pact(id: &str) -> bool {
    id.strip_prefix("familiar.")
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(friend, relic)| {
            familiar(friend) && matches!(relic, "mirror" | "ring" | "letter")
        })
}

fn victory(id: &str) -> bool {
    pact(id)
        || id.split_once('.').is_some_and(|(realm, ending)| {
            matches!(realm, "cathedral" | "mirrors" | "temple" | "tablet")
                && matches!(ending, "dawn" | "dusk" | "eclipse")
        })
}

fn cosmetic(id: &str) -> bool {
    matches!(
        id,
        "magician"
            | "fenrir"
            | "obsidian"
            | "blackmoon"
            | "dawn"
            | "starlight"
            | "nightfall"
            | "sunbeam"
            | "pearl"
            | "silver"
            | "amber"
            | "jade"
            | "opal"
            | "nova"
            | "umbra"
            | "aurora"
    )
}

fn list(ids: &[String], limit: usize, allowed: fn(&str) -> bool) -> bool {
    let mut seen = HashSet::new();
    ids.len() <= limit && ids.iter().all(|id| allowed(id) && seen.insert(id))
}

fn bonds(map: &BTreeMap<String, u8>) -> bool {
    map.iter().all(|(id, rank)| familiar(id) && *rank <= 4)
}

fn valid(value: &Value) -> bool {
    // Preserve absent optional fields when validating the Swift snapshot.
    // serde also decodes structs positionally; only named objects are valid.
    if !value.is_object() || !value["ledger"].is_object() || !value["familiars"].is_object() {
        return false;
    }
    let Ok(s) = Snapshot::deserialize(value) else {
        return false;
    };
    let l = s.ledger;
    s.schema.unwrap_or(1) == 1
        && list(&s.chosen, 3, cosmetic)
        && list(s.mastered.as_deref().unwrap_or_default(), 8, relic)
        && s.active_vision.as_deref().is_none_or(relic)
        && s.trial_vision.as_deref().is_none_or(relic)
        && list(&s.familiars.wins, 15, pact)
        && bonds(&s.familiars.bonds)
        && (l.day.is_empty() || day(&l.day))
        && l.available <= 1_000_000
        && l.discoveries <= 1_000_000
        && l.polish.unwrap_or_default() <= 1_000_000
        && list(&l.collection, 8, relic)
        && list(&l.drawn, 8, relic)
        && list(&l.choices, 3, relic)
        && l.last.as_deref().is_none_or(relic)
        && l.attuned.as_deref().is_none_or(relic)
        && l.trial
            .as_deref()
            .is_none_or(|id| matches!(id, "magician" | "fenrir" | "obsidian"))
        && bonds(&l.trust)
        && list(&l.victories, 27, victory)
        && l.seals
            .iter()
            .all(|(id, n)| matches!(id.as_str(), "blackmoon" | "dawn") && *n <= 6)
        && list(&l.latest_roads, 64, road)
        && list(l.earned_roads.as_deref().unwrap_or_default(), 256, road)
        && list(l.earned_days.as_deref().unwrap_or_default(), 256, day)
}

async fn current(s: &Platform, user: &str) -> Result<(i64, Option<Value>), Error> {
    sqlx::query_as(
        "SELECT COALESCE(a.revision, 0), a.state FROM users u
         LEFT JOIN arcana_sanctum a ON a.user_id = u.id WHERE u.id = $1",
    )
    .bind(user)
    .fetch_optional(&s.db.pool)
    .await?
    .ok_or(Error::Unauthorized)
}

pub(super) async fn read(State(s): State<Platform>, h: HeaderMap) -> Answer {
    let user = s.user_id(&h)?;
    let (revision, state) = current(&s, &user).await?;
    Ok(Json(
        json!({"success": true, "accountId": user, "revision": revision, "state": state}),
    ))
}

pub(super) async fn save(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(mut body): strict::Json<Save>,
) -> Answer {
    let user = s.user_id(&h)?;
    // The supplied ID is a session-change guard, never a lookup key.
    if body.account_id != user {
        return Err(Error::Forbidden.into());
    }
    if body.revision < 0 || !valid(&body.state) {
        return Err(Error::Invalid.into());
    }
    // A v1 backup can predate the version tag. Current clients decode it
    // as a required field, so every stored response must include it.
    if body.state["schema"].is_null() {
        body.state["schema"] = json!(1);
    }
    // A single conditional write arbitrates the race, including first use.
    // On conflict a fresh statement sees the winner even when the first
    // INSERT had to wait for a concurrent transaction to commit.
    let written: Option<i64> = if body.revision == 0 {
        sqlx::query_scalar(
            "INSERT INTO arcana_sanctum (user_id, revision, state)
             SELECT id, 1, $2 FROM users WHERE id = $1
             ON CONFLICT (user_id) DO NOTHING RETURNING revision",
        )
        .bind(&user)
        .bind(&body.state)
        .fetch_optional(&s.db.pool)
        .await?
    } else {
        sqlx::query_scalar(
            "UPDATE arcana_sanctum SET revision = revision + 1, state = $2, updated_at = now()
             WHERE user_id = $1 AND revision = $3 AND state <> $2 RETURNING revision",
        )
        .bind(&user)
        .bind(&body.state)
        .bind(body.revision)
        .fetch_optional(&s.db.pool)
        .await?
    };
    let (applied, revision, state) = match written {
        Some(revision) => (true, revision, Some(body.state)),
        None => {
            let (revision, state) = current(&s, &user).await?;
            let unchanged = revision == body.revision && state.as_ref() == Some(&body.state);
            (unchanged, revision, state)
        }
    };
    Ok(Json(
        json!({"success": true, "accountId": user, "applied": applied, "revision": revision, "state": state}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanctum_snapshots_cannot_change_entitlements_or_campaign_or_store_unbounded_data() {
        let legacy = json!({
            "ledger":{"day":"","available":0,"collection":[],"discoveries":0,
                "choices":[],"drawn":[],"previewReady":false,"trust":{},
                "victories":[],"seals":{},"latestRoads":[]},
            "familiars":{"bonds":{},"wins":[]},"chosen":[]
        });
        assert!(valid(&legacy));
        let full = super::super::tests::sanctum_snapshot();
        assert!(valid(&full));
        let mut styles = full.clone();
        styles["chosen"] = json!(["opal", "nova", "umbra"]);
        assert!(valid(&styles));
        styles["chosen"] = json!(["aurora"]);
        styles["mastered"] = json!([
            "wolf",
            "moth",
            "garden",
            "chains",
            "reflection",
            "flame",
            "crown",
            "storm"
        ]);
        styles["activeVision"] = json!("crown");
        styles["trialVision"] = json!("wolf");
        assert!(valid(&styles));
        for (root, key, value) in [
            ("", "userId", json!("visitor")),
            ("", "crowns", json!(5)),
            ("", "mastered", json!(["wolf", "wolf"])),
            ("", "mastered", json!(["wolf", "unknown"])),
            ("", "activeVision", json!("aurora")),
            ("", "trialVision", json!("forged")),
            ("", "visions", json!(["wolf"])),
            ("", "journeyEarned", json!(2)),
            ("", "owned", json!(["nova"])),
            ("", "schema", json!(2)),
            ("", "purchased", json!(["cathedral"])),
            ("", "campaign", json!({"level":9})),
            ("", "chosen", json!(["cathedral"])),
            ("/ledger", "trial", json!("temple")),
            ("/ledger", "xp", json!(1000)),
            ("/ledger", "day", json!("2026-02-29")),
            ("/ledger", "available", json!(-1)),
            ("/ledger", "choices", json!(["wolf", "wolf"])),
            ("/ledger", "attuned", json!("unknown")),
            ("/ledger", "seals", json!({"dawn":7})),
            (
                "/ledger",
                "latestRoads",
                json!((0..65).map(|id| id.to_string()).collect::<Vec<_>>()),
            ),
            (
                "/ledger",
                "earnedRoads",
                json!((0..257).map(|id| id.to_string()).collect::<Vec<_>>()),
            ),
            ("/ledger", "earnedDays", json!(["anything"])),
            ("/ledger", "victories", json!(["mirrors.unlocked"])),
            ("/familiars", "bonds", json!({"jupiter-stag":5})),
            ("/familiars", "wins", json!(["temple.dusk"])),
            ("/familiars", "owned", json!(true)),
        ] {
            let mut bad = full.clone();
            bad.pointer_mut(root).unwrap_or_else(|| panic!("{root}"))[key] = value;
            assert!(!valid(&bad), "{root} {key}");
        }
    }
}
