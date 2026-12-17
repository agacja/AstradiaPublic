//! Membership checks are separate from authentication. Social consent remains
//! owned by the social service; a subscription never substitutes for consent.
use super::{Error, Platform, Result, User};
use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What a membership opens. Pro is everything about the person; Markets is
/// all of that, and everything about the assets with it.
///
/// An account has two dates: the end of its membership, and `markets_until`,
/// how long the membership is a Markets one. No second date means for as long
/// as there is a membership: what every membership was before there were two
/// plans, so those kept everything without a change to their rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    Pro,
    Markets,
}
impl Plan {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pro => "pro",
            Self::Markets => "markets",
        }
    }
    /// The plan a stored word names. A row written before there were two
    /// plans has none, and was the one that is called Markets now.
    pub fn named(word: Option<&str>) -> Self {
        match word {
            Some("pro") => Self::Pro,
            _ => Self::Markets,
        }
    }
}
/// As it is called in front of a member.
impl std::fmt::Display for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Pro => "Pro",
            Self::Markets => "Markets",
        })
    }
}

impl User {
    /// Whether the account has a membership, of either plan.
    pub fn has_subscription_at(&self, now: DateTime<Utc>) -> bool {
        self.text("subscription_status") == "active" && self.runs("subscription_expires_at", now)
    }
    /// What the account's membership opens, if it has one.
    pub fn plan_at(&self, now: DateTime<Utc>) -> Option<Plan> {
        self.has_subscription_at(now).then(|| {
            if self.runs("markets_until", now) {
                Plan::Markets
            } else {
                Plan::Pro
            }
        })
    }
    /// Whether the account's membership opens what `plan` does.
    pub fn has_plan_at(&self, plan: Plan, now: DateTime<Utc>) -> bool {
        match self.plan_at(now) {
            Some(Plan::Markets) => true,
            Some(Plan::Pro) => plan == Plan::Pro,
            None => false,
        }
    }
    /// Whether a date of the account's is still ahead. No date has no end.
    fn runs(&self, date: &str, now: DateTime<Utc>) -> bool {
        match self.data.get(date) {
            None | Some(serde_json::Value::Null) => true,
            Some(value) => value
                .as_str()
                .and_then(super::db::timestamp)
                .is_some_and(|ends| ends > now),
        }
    }
}

impl Platform {
    /// Refuses a caller without a membership. What it asks for is Pro: either
    /// plan has it.
    pub async fn require_subscription(&self, headers: &HeaderMap) -> Result<()> {
        self.require_plan(&self.user_id(headers)?, Plan::Pro).await
    }
    pub async fn require_plan(&self, id: &str, plan: Plan) -> Result<()> {
        let user = self.db.membership(id).await?.ok_or(Error::Unauthorized)?;
        if !user.has_plan_at(plan, Utc::now()) {
            return Err(Error::SubscriptionRequired(plan));
        }
        Ok(())
    }
}

/// How a route that needs no session is kept from being used against the
/// service. Every such route is one of these three, and there is no fourth:
/// a route nobody has sorted needs a session.
#[derive(Debug)]
pub(super) enum Open {
    /// The same answer for everyone in the same minute. It is calculated once
    /// and handed out, so asking again costs nothing and nobody is counted.
    Shared,
    /// Work done for each request. A caller is counted by its network, and
    /// all anonymous callers together against the budget of that kind of
    /// work; a signed-in caller is counted as that member instead.
    Counted(&'static Anonymous),
    /// A payment provider's notice, proven by its signature.
    Signed,
}
use crate::security::Anonymous;
// The budgets below are for all anonymous callers together, in the worst
// minute (`burst + per_minute`). Each is set from what one request costs the
// parts of the service that members and the trading worker also use.

/// A guest's birth chart: one request to the astronomy service and a CPU
/// slot. At most 900 in a minute, of the 6,000 requests a minute that service
/// answers for everyone; a minute's trading decisions need a handful, and
/// members' forecasts are held to 3,000.
const CHART: Anonymous = Anonymous {
    name: "chart",
    site: 30,
    block: 120,
    burst: 300,
    per_minute: 600,
};
/// Two charts compared, for a guest or behind a member's link: two requests to
/// the astronomy service and a CPU slot. At most 450 in a minute; the charts
/// asked for are counted with the guests' own, in the allowance `charting`
/// keeps.
const COMPARE: Anonymous = Anonymous {
    name: "compare",
    site: 15,
    block: 60,
    burst: 150,
    per_minute: 300,
};
/// The market card: arithmetic on the minute's shared sky, with nothing asked
/// of the astronomy service, the database or the store.
const MARKET: Anonymous = Anonymous {
    name: "market",
    site: 60,
    block: 240,
    burst: 600,
    per_minute: 1_200,
};
/// A sign-in with the wallet provider's token. Until the token's signature
/// has been checked, a request costs that check alone, well under a
/// millisecond of CPU: 7,000 in the worst minute. What follows a good
/// signature is limited by the identity it proves, which no change of network
/// multiplies.
const SIGN_IN: Anonymous = Anonymous {
    name: "sign-in",
    site: 30,
    block: 120,
    burst: 1_000,
    per_minute: 6_000,
};
/// A password sign-in reads the account from the database and then takes one
/// of the two hashing slots.
const PASSWORD: Anonymous = Anonymous {
    name: "password",
    site: 30,
    block: 60,
    burst: 120,
    per_minute: 240,
};
/// A new password account is a hash and a row that stays. The app signs
/// people up through the wallet provider, so this is rare by design.
const REGISTER: Anonymous = Anonymous {
    name: "register",
    site: 5,
    block: 10,
    burst: 20,
    per_minute: 20,
};
/// A promo code or the list of payment currencies: one read of the database
/// or of the store.
const LOOKUP: Anonymous = Anonymous {
    name: "lookup",
    site: 30,
    block: 60,
    burst: 120,
    per_minute: 600,
};
/// An App Store notice. It is signed, but unlike a payment provider's keyed
/// digest the signature is on a chain of certificates: three public-key
/// checks before anything is known about the sender, 0.8 ms of CPU on a fast
/// desktop core (measured 2026-11-28) and a few times that on a shared one.
/// So the senders are counted. Apple sends a few notices a month for each
/// subscriber and sends a refused one again for days, so a budget spent by
/// someone else delays a renewal and loses none.
const APPLE_NOTICE: Anonymous = Anonymous {
    name: "apple-notice",
    site: 60,
    block: 120,
    burst: 240,
    per_minute: 600,
};
/// The routes that need no session, and what each is.
pub(super) fn open(path: &str) -> Option<Open> {
    Some(match path {
        "/api/astrology/eclipse"
        | "/api/astrology/retrogrades"
        | "/api/astrology/lunar-nodes"
        | "/api/astrology/global"
        | "/api/astrology/current-transits"
        | "/api/astrology/moon-phase"
        | "/api/astrology/raw-financial-data" => Open::Shared,
        "/api/astrology/natal-chart"
        | "/api/astrology/birth-totem"
        | "/api/astrology/chinese"
        | "/api/astrology/medicine-wheel"
        | "/api/astrology/day-lines" => Open::Counted(&CHART),
        // A challenge can likewise read two uncached skies: birth and the shared date.
        "/api/compare" | "/api/astrology/chart-challenge" => Open::Counted(&COMPARE),
        "/api/analysis/calculate" => Open::Counted(&MARKET),
        "/api/auth/privy" => Open::Counted(&SIGN_IN),
        "/api/auth/login" | "/api/auth/alchemy" => Open::Counted(&PASSWORD),
        "/api/auth/register" => Open::Counted(&REGISTER),
        // Birth cards are a sum over the date, and a tarot spread is drawn and
        // read from tables: no ephemeris, counted as a lookup.
        "/api/affiliate/validate-code"
        | "/api/nowpayments/currencies"
        | "/api/astrology/birth-cards"
        | "/api/pages"
        | "/api/tarot/spreads"
        | "/api/tarot/reading" => Open::Counted(&LOOKUP),
        "/api/stripe/webhook" | "/api/nowpayments/webhook" => Open::Signed,
        "/api/apple/notifications" => Open::Counted(&APPLE_NOTICE),
        // Behind a member's link: whose it is, and the reading with it.
        path => {
            let rest = path.strip_prefix("/api/compare/with/")?;
            match rest.strip_suffix("/reading") {
                Some(code) if super::compare::is_code(code) => Open::Counted(&COMPARE),
                None if super::compare::is_code(rest) => Open::Counted(&LOOKUP),
                _ => return None,
            }
        }
    })
}

/// The plan a route is part of, if it is part of one. Account recovery,
/// balances and closing existing positions remain reachable after expiry.
/// Batch personal readings have a separate account-bound check.
pub(super) fn required(path: &str) -> Option<Plan> {
    if about_assets(path) {
        Some(Plan::Markets)
    } else if about_the_person(path) {
        Some(Plan::Pro)
    } else {
        None
    }
}
/// Whether a route is one of the paid readings of the member's own chart.
fn about_the_person(path: &str) -> bool {
    path.starts_with("/api/briefings/")
        || matches!(
            path,
            "/api/astrology/astrocartography-interpretations"
                | "/api/compare/depth"
                | "/api/astrology/medical"
                | "/api/astrology/oracle"
                | "/api/astrology/wealth"
                | "/api/astrology/pick-a-day"
        )
        || path
            .strip_prefix("/api/compare/friends/")
            .is_some_and(|rest| rest.ends_with("/depth"))
}
/// Whether a route reads the assets, or trades them.
fn about_assets(path: &str) -> bool {
    if path.starts_with("/api/analysis/") {
        return !matches!(
            path,
            "/api/analysis/calculate" | "/api/analysis/natal-transit-scores-batch"
        );
    }
    if path.starts_with("/api/astrology/assets/") {
        return true;
    }
    if path.starts_with("/api/astrology/") {
        return matches!(
            path,
            "/api/astrology/signal"
                | "/api/astrology/signal/detailed"
                | "/api/astrology/transits"
                | "/api/astrology/transits-to-houses"
                | "/api/astrology/synastry"
                | "/api/astrology/synastry-aspects"
                | "/api/astrology/financial-synastry"
                | "/api/astrology/fibonacci-report"
                | "/api/astrology/comprehensive-analysis"
                | "/api/astrology/comprehensive-transits"
                | "/api/astrology/neptune-bubble"
                | "/api/astrology/pluto-transformation"
                | "/api/astrology/personalized-impacts"
        );
    }
    if path.starts_with("/api/trading-config/") {
        return !matches!(
            path,
            "/api/trading-config/disable"
                | "/api/trading-config/clear-key"
                | "/api/trading-config/status"
                | "/api/trading-config/balances"
                | "/api/trading-config/close-position"
                | "/api/trading-config/transfer"
        );
    }
    if path.starts_with("/api/bot-internal/") {
        return !matches!(
            path,
            "/api/bot-internal/activity"
                | "/api/bot-internal/live-positions"
                | "/api/bot-internal/my-scheduled-exits"
                | "/api/bot-internal/bot-status"
        );
    }
    path.starts_with("/api/signals/")
}

#[cfg(test)]
mod tests {
    /// Every route that needs no session, as the guard is told about it.
    #[test]
    fn every_route_without_a_session_is_shared_counted_or_signed() {
        use super::{Open, open};
        let kind = |path: &str| match open(path) {
            Some(Open::Shared) => "shared".to_owned(),
            Some(Open::Counted(kind)) => kind.name.to_owned(),
            Some(Open::Signed) => "signed".to_owned(),
            None => "session".to_owned(),
        };
        for path in [
            "/api/astrology/eclipse",
            "/api/astrology/retrogrades",
            "/api/astrology/lunar-nodes",
            "/api/astrology/global",
            "/api/astrology/current-transits",
            "/api/astrology/moon-phase",
            "/api/astrology/raw-financial-data",
        ] {
            assert_eq!(kind(path), "shared", "{path}");
        }
        assert_eq!(kind("/api/astrology/natal-chart"), "chart");
        assert_eq!(kind("/api/astrology/medical"), "session");
        assert_eq!(kind("/api/astrology/oracle"), "session");
        assert_eq!(kind("/api/analysis/calculate"), "market");
        assert_eq!(kind("/api/compare"), "compare");
        assert_eq!(kind("/api/astrology/chart-challenge"), "compare");
        assert_eq!(kind("/api/compare/with/0123456789"), "lookup");
        assert_eq!(kind("/api/compare/with/0123456789/reading"), "compare");
        assert_eq!(kind("/api/auth/privy"), "sign-in");
        assert_eq!(kind("/api/auth/login"), "password");
        assert_eq!(kind("/api/auth/alchemy"), "password");
        assert_eq!(kind("/api/auth/register"), "register");
        assert_eq!(kind("/api/affiliate/validate-code"), "lookup");
        assert_eq!(kind("/api/nowpayments/currencies"), "lookup");
        assert_eq!(kind("/api/stripe/webhook"), "signed");
        assert_eq!(kind("/api/nowpayments/webhook"), "signed");
        assert_eq!(kind("/api/apple/notifications"), "apple-notice");
        // Anything else needs a session, a route beside a public one too.
        for path in [
            "/api/auth/me",
            "/api/apple/transactions",
            "/api/astrology/signal",
            "/api/astrology/natal-chart/",
            "/api/bot-internal/active-traders",
            "/api/trading-config/status",
            "/api/compare/link",
            "/api/compare/with/",
            "/api/compare/with/short",
            "/api/compare/with/0123456789/",
            "/api/compare/with/0123456789/reading/more",
            "/api/compare/with/012345678O/reading",
        ] {
            assert_eq!(kind(path), "session", "{path}");
        }
    }
    /// A budget is what a flood of networks can make the service do, so each
    /// stays far inside what its work is taken from.
    #[test]
    fn anonymous_budgets_leave_the_shared_parts_to_members_and_trading() {
        use super::{APPLE_NOTICE, CHART, COMPARE, LOOKUP, MARKET, PASSWORD, REGISTER, SIGN_IN};
        let worst = |kind: &super::Anonymous| kind.burst + kind.per_minute;
        // Guests' charts: of the astronomy service's 6,000 requests a minute,
        // of which members' forecasts are held to 3,000.
        assert!(worst(&CHART) <= 1_000);
        // A comparison asks for two charts.
        assert!(worst(&COMPARE) <= 500);
        // Password sign-ins and new accounts: database reads and rows.
        assert!(worst(&PASSWORD) <= 600 && worst(&REGISTER) <= 60);
        assert!(worst(&LOOKUP) <= 1_000);
        // App Store notices: at a few milliseconds each, a few seconds of one
        // core in the worst minute.
        assert!(worst(&APPLE_NOTICE) <= 1_000);
        for kind in [
            &CHART,
            &COMPARE,
            &MARKET,
            &SIGN_IN,
            &PASSWORD,
            &REGISTER,
            &LOOKUP,
            &APPLE_NOTICE,
        ] {
            // No one site holds a block's share, and no one block more than
            // half of what everyone may take at once.
            assert!(kind.site < kind.block, "{}", kind.name);
            assert!(2 * kind.block <= kind.burst, "{}", kind.name);
        }
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn subscription_requires_active_status_and_unexpired_valid_date() {
        let now = "2026-11-09T12:00:00Z".parse().unwrap();
        for (status, expires, allowed) in [
            ("none", None, false),
            ("expired", None, false),
            ("cancelled", Some("2026-12-01T00:00:00Z"), false),
            ("active", None, true),
            ("active", Some("2026-12-01T00:00:00Z"), true),
            ("active", Some("2026-11-09T12:00:00Z"), false),
            ("active", Some("2026-11-08T12:00:00Z"), false),
            ("active", Some("invalid"), false),
        ] {
            let u = User {
                data: json!({"subscription_status":status,"subscription_expires_at":expires}),
            };
            assert_eq!(u.has_subscription_at(now), allowed, "{status} {expires:?}");
            // Without a second date a membership is a Markets one, as every
            // membership was before there were two plans.
            let plan = allowed.then_some(Plan::Markets);
            assert_eq!(u.plan_at(now), plan, "{status} {expires:?}");
            assert_eq!(u.has_plan_at(Plan::Pro, now), allowed);
            assert_eq!(u.has_plan_at(Plan::Markets, now), allowed);
        }
    }

    #[test]
    fn a_membership_is_a_markets_one_until_its_second_date() {
        let now = "2026-12-01T12:00:00Z".parse().unwrap();
        let month = Some("2026-12-31T00:00:00Z");
        for (status, expires, markets, plan) in [
            ("active", month, None, Some(Plan::Markets)),
            (
                "active",
                month,
                Some("2026-12-10T00:00:00Z"),
                Some(Plan::Markets),
            ),
            // As PostgreSQL writes a date without a zone.
            (
                "active",
                month,
                Some("2026-12-01T11:59:59"),
                Some(Plan::Pro),
            ),
            (
                "active",
                month,
                Some("2026-12-01T12:00:00"),
                Some(Plan::Pro),
            ),
            (
                "active",
                month,
                Some("1970-01-01T00:00:00"),
                Some(Plan::Pro),
            ),
            ("active", None, Some("1970-01-01T00:00:00"), Some(Plan::Pro)),
            // A date nobody can read opens nothing.
            ("active", month, Some("soon"), Some(Plan::Pro)),
            // The second date opens nothing by itself.
            (
                "active",
                Some("2026-11-30T00:00:00Z"),
                Some("2026-12-10T00:00:00Z"),
                None,
            ),
            ("expired", month, None, None),
            ("cancelled", month, Some("2026-12-10T00:00:00Z"), None),
        ] {
            let u = User {
                data: json!({"subscription_status":status,"subscription_expires_at":expires,"markets_until":markets}),
            };
            assert_eq!(u.plan_at(now), plan, "{status} {expires:?} {markets:?}");
            assert_eq!(u.has_plan_at(Plan::Pro, now), plan.is_some());
            assert_eq!(
                u.has_plan_at(Plan::Markets, now),
                plan == Some(Plan::Markets)
            );
        }
        assert_eq!(Plan::named(Some("pro")), Plan::Pro);
        assert_eq!(Plan::named(Some("markets")), Plan::Markets);
        // A row from before there were two plans.
        assert_eq!(Plan::named(None), Plan::Markets);
    }

    #[test]
    fn personal_social_billing_and_position_recovery_are_not_paywalled() {
        for path in [
            "/api/analysis/calculate",
            "/api/analysis/natal-transit-scores-batch",
            "/api/astrology/natal-chart",
            "/api/astrology/personal-calendar",
            "/api/auth/birth-data",
            "/api/social/friends",
            "/api/social/friends/a/synastry",
            "/api/stripe/create-checkout",
            "/api/trading-config/disable",
            "/api/trading-config/close-position",
            "/api/trading-config/transfer",
        ] {
            assert_eq!(required(path), None, "{path}");
        }
        for path in [
            "/api/briefings/daily",
            "/api/briefings/daily/audio",
            "/api/astrology/astrocartography-interpretations",
            "/api/compare/depth",
            "/api/compare/friends/user_1/depth",
            "/api/astrology/medical",
            "/api/astrology/oracle",
            "/api/astrology/wealth",
            "/api/astrology/pick-a-day",
        ] {
            assert_eq!(required(path), Some(Plan::Pro), "{path}");
        }
        for path in [
            "/api/compare",
            "/api/compare/link",
            "/api/compare/with/0123456789/reading",
            "/api/wellbeing/journal",
        ] {
            assert_eq!(required(path), None, "{path}");
        }
        for path in [
            "/api/analysis/kabbalah-scores",
            "/api/analysis/natal-transit-score",
            "/api/analysis/interpretation",
            "/api/astrology/assets/crypto/BTC/chart",
            "/api/astrology/signal",
            "/api/astrology/financial-synastry",
            "/api/bot-internal/my-signals",
            "/api/bot-internal/strategy",
            "/api/trading-config/enable",
            "/api/trading-config/manual-order",
        ] {
            assert_eq!(required(path), Some(Plan::Markets), "{path}");
        }
    }
}
