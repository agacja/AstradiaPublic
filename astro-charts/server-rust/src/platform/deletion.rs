//! Deleting an account, as the App Store asks of every app in which people
//! can make one.
//!
//! What goes is the member's row and everything kept for them alone, in the
//! database and in the state store. Two things stay. Payment and referral
//! records are the business's books, so they are kept without the account.
//! The sign-in at Privy is kept too: it also holds the member's own wallet,
//! and deleting it could lock them out of their funds. Signing in again later
//! starts a new, empty account.
//!
//! An account whose bot is on is not deleted. The bot is trading for it, and
//! deleting it would leave its positions with nobody watching them, so the
//! member switches it off first and decides about the positions themselves.
//! A card subscription is ended at Stripe before anything is deleted, so
//! nobody is billed for an account that is gone; if it cannot be ended,
//! nothing is deleted. An App Store subscription is the member's to cancel
//! at Apple, which the app tells them before they confirm.
use super::{Error, Platform, Result, refused};
use crate::security::strict;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::delete,
};
use serde::Deserialize;
use serde_json::json;

pub fn router() -> Router<Platform> {
    Router::new().route("/api/auth/account", delete(close))
}

/// What the app sends once the member has confirmed. The word guards against
/// a request sent by mistake; it proves nothing the session does not.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    confirm: String,
}
const CONFIRMATION: &str = "DELETE";

/// The member's rows that no cascade deletes with the account's row, with how
/// each table names the member. The social service makes some of these
/// tables, and a table it has not made yet is skipped.
const MEMBER_ROWS: [(&str, &str); 9] = [
    // Where the member's notifications went: the address of each phone.
    ("push_devices", "user_id=$1"),
    ("social_reports", "reporter_id=$1 OR reported_id=$1"),
    ("social_blocks", "blocker_id=$1 OR blocked_id=$1"),
    ("profile_comments", "profile_id=$1 OR author_id=$1"),
    ("synastry_consents", "user_lo=$1 OR user_hi=$1"),
    ("friendships", "requester_id=$1 OR addressee_id=$1"),
    ("social_seen", "user_id=$1"),
    ("bot_trades", "user_id=$1"),
    ("manual_marks", "user_id=$1"),
];
/// Records that are kept, without the account.
const KEPT_ROWS: [&str; 2] = ["payments", "referrals"];

/// What the state store keeps under the member's id alone. The keys that also
/// name a coin, a day or a month expire by themselves.
fn member_keys(id: &str) -> Vec<String> {
    [
        "strategy",
        "sizing",
        "settings",
        "signalenabled",
        "personalluck",
        "dailyloss",
        "configuration",
        "customcoins",
        "manualcoins",
        "exits",
        "native-exits",
        "native-trades",
        "native-positions",
        "trade-report",
        "prediction-keys",
    ]
    .iter()
    .map(|name| format!("{name}:{id}"))
    .collect()
}

fn bot_running() -> Response {
    refused(
        StatusCode::CONFLICT,
        "BOT_RUNNING",
        "Your trading bot is still on. Switch it off on astradia.xyz first, then delete your account here.",
    )
}

async fn close(
    State(s): State<Platform>,
    h: HeaderMap,
    strict::Json(b): strict::Json<Confirmation>,
) -> Result<Response> {
    let id = s.user_id(&h)?;
    if b.confirm != CONFIRMATION {
        return Err(Error::Invalid);
    }
    // Under the account's lease, as switching the bot off is, so no cycle of
    // the worker is part-way through the account while it goes. Detached from
    // the request: a phone that loses its connection does not stop it halfway.
    let (store, member) = (s.core.store.clone(), id.clone());
    super::account_task(store, &id, super::ACCOUNT_WAIT, async move {
        delete_account(&s, &member).await
    })
    .await
}

async fn delete_account(s: &Platform, id: &str) -> Result<Response> {
    let row: Option<(Option<bool>, Option<String>)> =
        sqlx::query_as("SELECT trading_bot_enabled, stripe_subscription_id FROM users WHERE id=$1")
            .bind(id)
            .fetch_optional(&s.db.pool)
            .await?;
    let Some((bot, subscription)) = row else {
        return Err(Error::Unauthorized);
    };
    if bot == Some(true) {
        return Ok(bot_running());
    }
    // Before anything is deleted, and outside the transaction: it waits on
    // Stripe.
    if let Some(subscription) = subscription.filter(|id| !id.is_empty()) {
        super::billing::end_card_subscription(s, &subscription).await?;
    }
    let mut tx = s.db.pool.begin().await?;
    // The row is locked first. Until the transaction ends the bot cannot be
    // switched on, and no friendship or comment can be made that names it.
    let bot: Option<Option<bool>> =
        sqlx::query_scalar("SELECT trading_bot_enabled FROM users WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    match bot {
        None => return Err(Error::Unauthorized),
        Some(Some(true)) => return Ok(bot_running()),
        Some(_) => {}
    }
    for (table, member) in MEMBER_ROWS {
        if present(&mut tx, table).await? {
            sqlx::query(&format!("DELETE FROM {table} WHERE {member}"))
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    for table in KEPT_ROWS {
        if present(&mut tx, table).await? {
            sqlx::query(&format!("UPDATE {table} SET user_id=NULL WHERE user_id=$1"))
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // Nothing reads these once the account is gone, and an id is never given
    // out again. A key that could not be removed is said, not retried.
    for key in member_keys(id) {
        if s.core.store.delete(&key).await.is_err() {
            tracing::warn!(
                target: "astradia::account",
                error_code = "deleted_account_state_left",
                "A key of a deleted account was not removed from the state store"
            );
        }
    }
    tracing::info!(target: "astradia::account", "An account was deleted");
    Ok(Json(json!({"success":true})).into_response())
}

/// Whether a table exists, resolved as the statements that follow resolve it.
async fn present(conn: &mut sqlx::PgConnection, table: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT to_regclass($1::text) IS NOT NULL")
            .bind(table)
            .fetch_one(conn)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use crate::platform::tests::{call, database, drop_database, platform_on};
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    /// The social service's tables, from its own migrations.
    const SOCIAL: [&str; 8] = [
        include_str!("../../../server-go/migrations/000002_social.up.sql"),
        include_str!("../../../server-go/migrations/000003_synastry_status.up.sql"),
        include_str!("../../../server-go/migrations/000004_avatar.up.sql"),
        include_str!("../../../server-go/migrations/000005_wall.up.sql"),
        include_str!("../../../server-go/migrations/000006_nick.up.sql"),
        include_str!("../../../server-go/migrations/000007_seen.up.sql"),
        include_str!("../../../server-go/migrations/000008_safety.up.sql"),
        include_str!("../../../server-go/migrations/000010_push_devices.up.sql"),
    ];

    #[tokio::test]
    async fn a_member_deletes_their_account_and_only_the_books_stay() {
        let Some(db) = database().await else {
            eprintln!(
                "Skipped database integration: set PLATFORM_TEST_DATABASE_URL to a disposable loopback database"
            );
            return;
        };
        db.init_audio_briefings().await.unwrap();
        for sql in SOCIAL {
            sqlx::raw_sql(sql).execute(&db.pool).await.unwrap();
        }
        for (id, bot) in [("leaving", false), ("friend", false), ("trader", true)] {
            sqlx::query(
                "INSERT INTO users(id,email,trading_bot_enabled,birth_date) VALUES($1,$1||'@example.test',$2,'1990-01-01')",
            )
            .bind(id)
            .bind(bot)
            .execute(&db.pool)
            .await
            .unwrap();
        }
        sqlx::raw_sql(
            "INSERT INTO wellbeing_journal(user_id,entry_date,payload,revision) VALUES('leaving','2026-01-02','\\x00','r1');
             INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES('fr1','leaving','friend','accepted');
             INSERT INTO profile_comments(id,profile_id,author_id,body) VALUES('c1','friend','leaving','hi'),('c2','leaving','friend','hey');
             INSERT INTO synastry_consents(id,user_lo,user_hi,requested_by,status) VALUES('s1','friend','leaving','friend','accepted');
             INSERT INTO social_seen(user_id) VALUES('leaving');
             INSERT INTO social_blocks(blocker_id,blocked_id) VALUES('friend','leaving');
             INSERT INTO social_reports(id,reporter_id,reported_id,reason) VALUES('rp1','friend','leaving','spam');
             INSERT INTO push_devices(token,user_id) VALUES(decode(repeat('ab',32),'hex'),'leaving'),(decode(repeat('cd',32),'hex'),'friend');
             INSERT INTO payments(id,user_id,provider,amount,currency,status) VALUES('p1','leaving','nowpayments',10,'USD','completed');
             INSERT INTO bot_trades(user_id,coin,action,side,status) VALUES('leaving','BTC','open','long','filled');",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        let (s, store) = platform_on(db.clone());
        crate::state::Store::put(store.as_ref(), "strategy:leaving", json!("x"), 0)
            .await
            .unwrap();
        crate::state::Store::put(store.as_ref(), "strategy:friend", json!("y"), 0)
            .await
            .unwrap();
        let session = |id: &str| {
            format!(
                "Bearer {}",
                s.core
                    .auth
                    .issue_session(id, &format!("{id}@example.test"))
                    .unwrap()
            )
        };
        let (leaving, trader) = (session("leaving"), session("trader"));
        let app = crate::platform::router(s.clone());
        let path = "/api/auth/account";
        let confirmed = json!({"confirm":"DELETE"});
        // Nothing happens without a session, without the word, or with more.
        for (token, body, expected) in [
            (
                "Bearer invalid",
                confirmed.clone(),
                StatusCode::UNAUTHORIZED,
            ),
            (
                leaving.as_str(),
                json!({"confirm":"yes"}),
                StatusCode::BAD_REQUEST,
            ),
            (leaving.as_str(), json!({}), StatusCode::BAD_REQUEST),
            (
                leaving.as_str(),
                json!({"confirm":"DELETE","user":"friend"}),
                StatusCode::BAD_REQUEST,
            ),
        ] {
            let answer = call(&app, "DELETE", path, ("authorization", token), body).await;
            assert_eq!(answer.0, expected);
        }
        // A member whose bot is on is told to switch it off; nothing goes.
        let answer = call(
            &app,
            "DELETE",
            path,
            ("authorization", &trader),
            confirmed.clone(),
        )
        .await;
        assert_eq!(answer.0, StatusCode::CONFLICT);
        assert_eq!(answer.1["code"], "BOT_RUNNING");
        let count = |sql: &'static str| {
            let pool = db.pool.clone();
            async move {
                sqlx::query_scalar::<_, i64>(sql)
                    .fetch_one(&pool)
                    .await
                    .unwrap()
            }
        };
        assert_eq!(count("SELECT count(*) FROM users").await, 3);
        // The member's own account goes, with everything that was theirs.
        let answer = call(
            &app,
            "DELETE",
            path,
            ("authorization", &leaving),
            confirmed.clone(),
        )
        .await;
        assert_eq!(answer.0, StatusCode::OK);
        assert_eq!(answer.1, json!({"success":true}));
        assert_eq!(
            count("SELECT count(*) FROM users WHERE id='leaving'").await,
            0
        );
        for sql in [
            "SELECT count(*) FROM wellbeing_journal",
            "SELECT count(*) FROM friendships",
            "SELECT count(*) FROM profile_comments",
            "SELECT count(*) FROM synastry_consents",
            "SELECT count(*) FROM social_seen",
            "SELECT count(*) FROM social_blocks",
            "SELECT count(*) FROM social_reports",
            "SELECT count(*) FROM bot_trades",
        ] {
            assert_eq!(count(sql).await, 0, "{sql}");
        }
        // Their phone is no longer told anything; their friend's still is.
        assert_eq!(
            count("SELECT count(*) FROM push_devices WHERE user_id='friend'").await,
            1
        );
        assert_eq!(count("SELECT count(*) FROM push_devices").await, 1);
        // The books stay, naming no account.
        assert_eq!(
            count("SELECT count(*) FROM payments WHERE id='p1' AND user_id IS NULL").await,
            1
        );
        // Everyone else is untouched.
        assert_eq!(
            count("SELECT count(*) FROM users WHERE id IN ('friend','trader')").await,
            2
        );
        let kept = crate::state::Store::get(store.as_ref(), "strategy:friend")
            .await
            .unwrap();
        assert_eq!(kept, Some(json!("y")));
        let gone = crate::state::Store::get(store.as_ref(), "strategy:leaving")
            .await
            .unwrap();
        assert_eq!(gone, None);
        // The session no longer opens anything, and asking again changes nothing.
        let answer = call(
            &app,
            "GET",
            "/api/auth/verify",
            ("authorization", &leaving),
            Value::Null,
        )
        .await;
        assert_eq!(answer.0, StatusCode::UNAUTHORIZED);
        let answer = call(&app, "DELETE", path, ("authorization", &leaving), confirmed).await;
        assert_eq!(answer.0, StatusCode::UNAUTHORIZED);
        drop_database(db).await;
    }
}
