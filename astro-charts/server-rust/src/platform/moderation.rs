//! Acting on reports: what the people who run Astradia need to remove what
//! breaks the rules and to keep its author out of Friends.
//!
//! A member reports another through the social service, which stores the
//! report (`social_reports`). The routes here are for an operator only: they
//! take the service's own secret, sent by hand, as the stop and the store's
//! mark do (production has no separate operator key, and one would open the
//! debug routes along with these). They list the reports nobody has answered
//! yet, and answer one: by dismissing it, by removing the comment it names,
//! or by closing Friends for the member it names.
//!
//! Closing Friends for a member ends every friendship of theirs and removes
//! what they wrote and what was written to them; from then on the social
//! service answers them nothing (its own gate reads `social_bans`, a table of
//! its migrations). The rest of their account, and what they paid for, is
//! untouched. A ban names the sign-in identity and the e-mail address, not
//! the account, so deleting the account and signing up again does not lift
//! it.
use super::{Error, Platform, Result};
use crate::security::{Principal, strict};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn router() -> Router<Platform> {
    Router::new()
        .route("/api/moderation/reports", get(reports))
        .route("/api/moderation/reports/{id}", post(answer))
        .route("/api/moderation/bans", get(bans).post(ban).delete(unban))
        .route_layer(axum::middleware::from_fn(only_operator))
}

/// Only the service's own secret opens these routes; a member's session never
/// does. It is asked before anything of the request is read, so a member is
/// refused whatever they sent. The guard in front of every route has already
/// checked the credential and left who the caller is on the request.
async fn only_operator(req: Request, next: Next) -> Response {
    match req.extensions().get::<Principal>() {
        Some(Principal::Bot) => next.run(req).await,
        _ => Error::Forbidden.into_response(),
    }
}

/// The reports nobody has answered, the oldest first, with what an operator
/// needs to judge each: who, why, the comment's words as they read when it was
/// reported, whether it still stands, and how often the member was reported.
async fn open_reports(s: &Platform) -> Result<Value> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(t ORDER BY t.\"createdAt\"), '[]'::jsonb) FROM (\
           SELECT r.id, r.reason, r.created_at AS \"createdAt\", \
                  r.reporter_id AS \"reporterId\", a.nick AS \"reporterNick\", \
                  r.reported_id AS \"reportedId\", b.nick AS \"reportedNick\", \
                  r.comment_id AS \"commentId\", r.comment_body AS \"commentBody\", \
                  EXISTS (SELECT 1 FROM profile_comments c WHERE c.id = r.comment_id) AS \"commentStands\", \
                  (SELECT count(*) FROM social_reports x WHERE x.reported_id = r.reported_id) AS \"reportsAboutMember\" \
           FROM social_reports r \
           LEFT JOIN users a ON a.id = r.reporter_id \
           LEFT JOIN users b ON b.id = r.reported_id \
           WHERE r.resolved_at IS NULL ORDER BY r.created_at LIMIT 200) t",
    )
    .fetch_one(&s.db.pool)
    .await?)
}

/// What an operator may do with a report.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Action {
    /// Nothing breaks the rules.
    Dismiss,
    /// The comment goes; its author stays.
    Remove,
    /// Friends is closed for the member reported.
    Ban,
}

/// Answers one open report, and with it every other open report about the
/// same comment (`Remove`) or the same member (`Ban`). `NotFound` when the
/// report is not open.
async fn answer_report(s: &Platform, id: &str, action: Action) -> Result<()> {
    let mut tx = s.db.pool.begin().await?;
    let report: Option<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT reported_id, comment_id, reason FROM social_reports \
         WHERE id=$1 AND resolved_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (member, comment, reason) = report.ok_or(Error::NotFound)?;
    match action {
        Action::Dismiss => {}
        Action::Remove => {
            let comment = comment.ok_or(Error::Invalid)?;
            sqlx::query("DELETE FROM profile_comments WHERE id=$1")
                .bind(&comment)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE social_reports SET resolved_at=now() WHERE comment_id=$1 AND resolved_at IS NULL")
                .bind(&comment)
                .execute(&mut *tx)
                .await?;
        }
        Action::Ban => {
            // A member who has deleted their account since is not there to
            // ban; the report is answered all the same.
            close_friends(&mut tx, &member, &reason).await?;
        }
    }
    sqlx::query("UPDATE social_reports SET resolved_at=now() WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Closes Friends for a member, inside the caller's transaction. `false` when
/// no such account exists.
async fn close_friends(conn: &mut sqlx::PgConnection, member: &str, reason: &str) -> Result<bool> {
    // The row is locked first: until the transaction ends nothing new can be
    // stored that names the member, and after it the ban keeps them out.
    let row: Option<(Option<String>, String)> =
        sqlx::query_as("SELECT alchemy_id, lower(email) FROM users WHERE id=$1 FOR UPDATE")
            .bind(member)
            .fetch_optional(&mut *conn)
            .await?;
    let Some((identity, email)) = row else {
        return Ok(false);
    };
    for name in [identity.unwrap_or_default(), email] {
        if !name.is_empty() {
            sqlx::query(
                "INSERT INTO social_bans(identity, reason) VALUES($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(name)
            .bind(reason)
            .execute(&mut *conn)
            .await?;
        }
    }
    for statement in [
        "DELETE FROM profile_comments WHERE profile_id=$1 OR author_id=$1",
        "DELETE FROM synastry_consents WHERE user_lo=$1 OR user_hi=$1",
        "DELETE FROM friendships WHERE requester_id=$1 OR addressee_id=$1",
        "UPDATE social_reports SET resolved_at=now() WHERE reported_id=$1 AND resolved_at IS NULL",
    ] {
        sqlx::query(statement)
            .bind(member)
            .execute(&mut *conn)
            .await?;
    }
    tracing::info!(target: "astradia::moderation", "Friends was closed for a member");
    Ok(true)
}

async fn reports(State(s): State<Platform>) -> Result<Json<Value>> {
    Ok(Json(
        json!({"success":true,"reports":open_reports(&s).await?}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    action: Action,
}
async fn answer(
    State(s): State<Platform>,
    Path(id): Path<String>,
    strict::Json(b): strict::Json<Answer>,
) -> Result<Json<Value>> {
    answer_report(&s, &id, b.action).await?;
    Ok(Json(json!({"success":true})))
}

async fn bans(State(s): State<Platform>) -> Result<Json<Value>> {
    let bans: Value = sqlx::query_scalar(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object('identity', identity, 'reason', reason, \
         'createdAt', created_at) ORDER BY created_at), '[]'::jsonb) FROM social_bans",
    )
    .fetch_one(&s.db.pool)
    .await?;
    Ok(Json(json!({"success":true,"bans":bans})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Ban {
    user_id: String,
}
async fn ban(State(s): State<Platform>, strict::Json(b): strict::Json<Ban>) -> Result<Json<Value>> {
    let mut tx = s.db.pool.begin().await?;
    if !close_friends(&mut tx, &b.user_id, "operator").await? {
        return Err(Error::NotFound);
    }
    tx.commit().await?;
    Ok(Json(json!({"success":true})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lift {
    identity: String,
}
/// Lifts one ban by the identity it names. Friendships it ended do not come
/// back; the member may make friends again.
async fn unban(
    State(s): State<Platform>,
    strict::Json(b): strict::Json<Lift>,
) -> Result<Json<Value>> {
    let lifted = sqlx::query("DELETE FROM social_bans WHERE identity=$1")
        .bind(&b.identity)
        .execute(&s.db.pool)
        .await?
        .rows_affected();
    Ok(Json(json!({"success":lifted > 0})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tests::{BOT_SECRET, call, database, drop_database, platform_on};
    use axum::http::StatusCode;

    /// The social service's tables, from its own migrations.
    const SOCIAL: [&str; 8] = [
        include_str!("../../../server-go/migrations/000002_social.up.sql"),
        include_str!("../../../server-go/migrations/000003_synastry_status.up.sql"),
        include_str!("../../../server-go/migrations/000004_avatar.up.sql"),
        include_str!("../../../server-go/migrations/000005_wall.up.sql"),
        include_str!("../../../server-go/migrations/000006_nick.up.sql"),
        include_str!("../../../server-go/migrations/000007_seen.up.sql"),
        include_str!("../../../server-go/migrations/000008_safety.up.sql"),
        include_str!("../../../server-go/migrations/000009_bans.up.sql"),
    ];

    #[tokio::test]
    async fn reports_are_answered_and_a_ban_outlives_the_account() {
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
        sqlx::raw_sql(
            "INSERT INTO users(id,email,alchemy_id,nick) VALUES
               ('me','me@example.test','did:privy:me','me'),
               ('pest','Pest@Example.test','did:privy:pest','pest'),
               ('pal','pal@example.test',NULL,'pal');
             INSERT INTO friendships(id,requester_id,addressee_id,status) VALUES
               ('f1','pest','me','accepted'),('f2','pal','me','accepted'),('f3','pest','pal','pending');
             INSERT INTO profile_comments(id,profile_id,author_id,body) VALUES
               ('c1','me','pest','rude'),('c2','me','pal','kind'),('c3','pest','me','reply'),('c4','me','pest','ruder');
             INSERT INTO synastry_consents(id,user_lo,user_hi,requested_by,status) VALUES('s1','me','pest','me','accepted');
             INSERT INTO social_reports(id,reporter_id,reported_id,reason,comment_id,comment_body,created_at) VALUES
               ('r1','me','pest','harassment','c1','rude',now()-interval '3 minutes'),
               ('r2','pal','pest','harassment','c1','rude',now()-interval '2 minutes'),
               ('r3','me','pest','hate','c4','ruder',now()-interval '1 minute'),
               ('r4','me','pal','spam',NULL,NULL,now());",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        let (s, _) = platform_on(db.clone());
        let count = |sql: &'static str| {
            let pool = db.pool.clone();
            async move {
                sqlx::query_scalar::<_, i64>(sql)
                    .fetch_one(&pool)
                    .await
                    .unwrap()
            }
        };

        // Nobody but the operator is answered: not a stranger, not a member.
        let app = crate::platform::router(s.clone());
        let member = format!(
            "Bearer {}",
            s.core.auth.issue_session("me", "me@example.test").unwrap()
        );
        for (method, path) in [
            ("GET", "/api/moderation/reports"),
            ("POST", "/api/moderation/reports/r1"),
            ("GET", "/api/moderation/bans"),
            ("POST", "/api/moderation/bans"),
            ("DELETE", "/api/moderation/bans"),
        ] {
            let body = json!({"action":"ban","userId":"pal","identity":"x"});
            let stranger = call(&app, method, path, ("x-bot-secret", "guess"), body.clone()).await;
            assert_eq!(stranger.0, StatusCode::UNAUTHORIZED, "{method} {path}");
            let signed_in = call(&app, method, path, ("authorization", &member), body).await;
            assert_eq!(signed_in.0, StatusCode::FORBIDDEN, "{method} {path}");
        }
        assert_eq!(count("SELECT count(*) FROM social_bans").await, 0);
        // The operator reads the same list over the route.
        let operator = ("x-bot-secret", BOT_SECRET);
        let listed = call(
            &app,
            "GET",
            "/api/moderation/reports",
            operator,
            Value::Null,
        )
        .await;
        assert_eq!(listed.0, StatusCode::OK);
        assert_eq!(listed.1["reports"].as_array().unwrap().len(), 4);

        // What an operator reads: the open reports, oldest first.
        let open = open_reports(&s).await.unwrap();
        let ids: Vec<_> = open
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].clone())
            .collect();
        assert_eq!(ids, [json!("r1"), json!("r2"), json!("r3"), json!("r4")]);
        assert_eq!(open[0]["reportedNick"], "pest");
        assert_eq!(open[0]["commentBody"], "rude");
        assert_eq!(open[0]["commentStands"], true);
        assert_eq!(open[0]["reportsAboutMember"], 3);

        // Dismissed: nothing changes but the report.
        answer_report(&s, "r4", Action::Dismiss).await.unwrap();
        assert!(matches!(
            answer_report(&s, "r4", Action::Dismiss).await,
            Err(Error::NotFound)
        ));
        // A report about a member has no comment to remove.
        assert!(matches!(
            answer_report(&s, "nothing", Action::Remove).await,
            Err(Error::NotFound)
        ));

        // Removed: the comment goes, with both reports about it; its author
        // and everything else stay.
        answer_report(&s, "r1", Action::Remove).await.unwrap();
        assert_eq!(
            count("SELECT count(*) FROM profile_comments WHERE id='c1'").await,
            0
        );
        assert_eq!(count("SELECT count(*) FROM profile_comments").await, 3);
        assert_eq!(
            count("SELECT count(*) FROM social_reports WHERE resolved_at IS NULL").await,
            1
        );
        assert_eq!(count("SELECT count(*) FROM social_bans").await, 0);

        // Banned: every friendship and comment of theirs goes, everyone
        // else's stays, and nothing about them is left open.
        answer_report(&s, "r3", Action::Ban).await.unwrap();
        // The ban names the sign-in identity and the address in lower case,
        // which is what the social service's gate matches an account by.
        let named: Vec<String> =
            sqlx::query_scalar("SELECT identity FROM social_bans ORDER BY identity")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(named, ["did:privy:pest", "pest@example.test"]);
        assert_eq!(count("SELECT count(*) FROM friendships").await, 1);
        assert_eq!(count("SELECT count(*) FROM profile_comments").await, 1);
        assert_eq!(count("SELECT count(*) FROM synastry_consents").await, 0);
        assert_eq!(
            count("SELECT count(*) FROM social_reports WHERE resolved_at IS NULL").await,
            0
        );
        // The account itself, and everyone else's, is untouched.
        assert_eq!(count("SELECT count(*) FROM users").await, 3);
        // Banning again changes nothing; a member who is gone cannot be.
        let mut tx = db.pool.begin().await.unwrap();
        assert!(close_friends(&mut tx, "pest", "operator").await.unwrap());
        assert!(!close_friends(&mut tx, "nobody", "operator").await.unwrap());
        tx.commit().await.unwrap();
        assert_eq!(count("SELECT count(*) FROM social_bans").await, 2);
        // The same over the routes: a ban by account, the list, and lifting one.
        let banned = call(
            &app,
            "POST",
            "/api/moderation/bans",
            operator,
            json!({"userId":"pal"}),
        )
        .await;
        assert_eq!(banned.0, StatusCode::OK);
        let nobody = call(
            &app,
            "POST",
            "/api/moderation/bans",
            operator,
            json!({"userId":"nobody"}),
        )
        .await;
        assert_eq!(nobody.0, StatusCode::NOT_FOUND);
        let extra = call(
            &app,
            "POST",
            "/api/moderation/bans",
            operator,
            json!({"userId":"pal","why":"x"}),
        )
        .await;
        assert_eq!(extra.0, StatusCode::BAD_REQUEST);
        let list = call(&app, "GET", "/api/moderation/bans", operator, Value::Null).await;
        assert_eq!(list.1["bans"].as_array().unwrap().len(), 3);
        let lifted = call(
            &app,
            "DELETE",
            "/api/moderation/bans",
            operator,
            json!({"identity":"pal@example.test"}),
        )
        .await;
        assert_eq!(lifted.1, json!({"success":true}));
        let again = call(
            &app,
            "DELETE",
            "/api/moderation/bans",
            operator,
            json!({"identity":"pal@example.test"}),
        )
        .await;
        assert_eq!(again.1, json!({"success":false}));
        let unknown = call(
            &app,
            "POST",
            "/api/moderation/reports/r9",
            operator,
            json!({"action":"dismiss"}),
        )
        .await;
        assert_eq!(unknown.0, StatusCode::NOT_FOUND);
        let wrong = call(
            &app,
            "POST",
            "/api/moderation/reports/r9",
            operator,
            json!({"action":"delete"}),
        )
        .await;
        assert_eq!(wrong.0, StatusCode::BAD_REQUEST);
        drop_database(db).await;
    }
}
