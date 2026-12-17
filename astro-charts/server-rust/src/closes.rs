//! Daily closes of US-listed shares, which the exchange has young markets of
//! or none at all.
//!
//! They come from the data behind nasdaq.com's own pages (the owner's choice
//! of 2026-12-01): free, without a contract and without a promise. So nothing
//! leans on it. A failing source is asked again only after a pause, shares
//! fall back on the closes read last while those are recent, then on their
//! market on the exchange where there is one, and without either the signal
//! says that prices are unavailable, as for any other asset. The closes decide
//! a trend and are shown nowhere.
//!
//! Shares trade on weekdays, and the readers of a candle set count days. A
//! day without trading carries the close before it, so a set reads like that
//! of a market that never closes.
use crate::{
    exchange::{ExchangeError, Result, bounded_json},
    flight,
};
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc, Weekday};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::time::Instant;

/// How long the source may take. A page waits for it.
const TIMEOUT: Duration = Duration::from_secs(5);
/// How long a source that failed is left alone, for every share.
const PAUSE: Duration = Duration::from_secs(600);
/// How long a set is kept that may still be missing the last day's close: it
/// is published some hours after the market shuts, or the day was a holiday.
const LATE: Duration = Duration::from_secs(3600);
/// Calendar days asked for.
const DAYS: u64 = 60;
/// Closes older than this many days say nothing about today.
const STALE_DAYS: i64 = 6;
const DAY_MS: i64 = 86_400_000;
const MAX_BYTES: usize = 200_000;

/// A share's trading days with their closes, oldest first.
type Rows = Arc<Vec<(NaiveDate, f64)>>;

pub struct Closes {
    http: reqwest::Client,
    base: Arc<str>,
    kept: flight::Cached<(String, i64), Rows, ExchangeError>,
    /// The rows read last, for when the source fails.
    last: Mutex<HashMap<String, Rows>>,
    /// Until when the source is left alone.
    paused: Mutex<Option<Instant>>,
}
impl Closes {
    pub fn new(http: reqwest::Client) -> Self {
        Self::at(http, "https://api.nasdaq.com")
    }
    /// A source served at `base`.
    pub fn at(http: reqwest::Client, base: &str) -> Self {
        Self {
            http,
            base: base.into(),
            kept: flight::Cached::new(LATE, 256),
            last: Mutex::default(),
            paused: Mutex::default(),
        }
    }
    /// One candle for every calendar day before `decision`, each with its open
    /// time `t` and its close `c`, as [`crate::exchange::Info::candles`] gives
    /// them.
    pub async fn candles(&self, ticker: &str, decision: i64) -> Result<Arc<Value>> {
        let before = day_of(decision).ok_or(ExchangeError::Data)?;
        let lifetime = |rows: &Rows| {
            if rows.last().map(|(day, _)| *day) == Some(last_weekday(before)) {
                // All there is to know until the next day's decisions.
                Duration::from_secs(86_400)
            } else {
                LATE
            }
        };
        let key = (ticker.to_owned(), decision);
        let rows = match self
            .kept
            .get_judged(key, lifetime, || self.fetch(ticker, before))
            .await
        {
            Ok(rows) => rows,
            Err(error) => self.held(ticker).ok_or(error)?,
        };
        filled(&rows, before).map(Arc::new)
    }
    fn held(&self, ticker: &str) -> Option<Rows> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(ticker)
            .cloned()
    }
    async fn fetch(&self, ticker: &str, before: NaiveDate) -> Result<Rows> {
        {
            let paused = self.paused.lock().unwrap_or_else(PoisonError::into_inner);
            if paused.is_some_and(|until| Instant::now() < until) {
                return Err(ExchangeError::Unavailable);
            }
        }
        let read = self.ask(ticker, before).await;
        match &read {
            Ok(rows) => {
                self.last
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(ticker.to_owned(), rows.clone());
            }
            // An answer that is no answer for this share is this share's own
            // trouble. Silence or a refusal is the source's.
            Err(ExchangeError::Data) => {}
            Err(_) => {
                tracing::warn!(
                    target: "astradia::closes",
                    error_code = "closes_unavailable",
                    "The source of share closes did not answer; it is left alone for a while"
                );
                *self.paused.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some(Instant::now() + PAUSE);
            }
        }
        read
    }
    async fn ask(&self, ticker: &str, before: NaiveDate) -> Result<Rows> {
        let from = before.checked_sub_days(Days::new(DAYS));
        let to = before.checked_sub_days(Days::new(1));
        let (Some(from), Some(to)) = (from, to) else {
            return Err(ExchangeError::Data);
        };
        let response = self
            .http
            .get(format!("{}/api/quote/{ticker}/historical", self.base))
            .query(&[
                ("assetclass", "stocks"),
                ("fromdate", &from.to_string()),
                ("todate", &to.to_string()),
                ("limit", "60"),
            ])
            .header("user-agent", "Mozilla/5.0")
            .header("accept", "application/json")
            .timeout(TIMEOUT)
            .send()
            .await
            .map_err(|_| ExchangeError::Unavailable)?;
        if !response.status().is_success() {
            return Err(ExchangeError::Unavailable);
        }
        rows(&bounded_json(response, MAX_BYTES).await?)
    }
}

/// The UTC day a moment is in.
fn day_of(millis: i64) -> Option<NaiveDate> {
    DateTime::<Utc>::from_timestamp_millis(millis).map(|at| at.date_naive())
}

/// The last weekday before `day`.
fn last_weekday(day: NaiveDate) -> NaiveDate {
    let back = match day.weekday() {
        Weekday::Mon => 3,
        Weekday::Sun => 2,
        _ => 1,
    };
    day.checked_sub_days(Days::new(back)).unwrap_or(day)
}

/// The trading days of an answer, oldest first. A row that cannot be read is
/// left out; an answer without any is no answer.
fn rows(answer: &Value) -> Result<Rows> {
    let mut rows: Vec<(NaiveDate, f64)> = answer["data"]["tradesTable"]["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let day = NaiveDate::parse_from_str(row["date"].as_str()?, "%m/%d/%Y").ok()?;
            let close: String = row["close"]
                .as_str()?
                .chars()
                .filter(|c| !matches!(c, '$' | ','))
                .collect();
            let close: f64 = close.parse().ok()?;
            (close.is_finite() && close > 0.).then_some((day, close))
        })
        .collect();
    rows.sort_by_key(|(day, _)| *day);
    rows.dedup_by_key(|(day, _)| *day);
    if rows.is_empty() {
        return Err(ExchangeError::Data);
    }
    Ok(Arc::new(rows))
}

/// A candle for every day from the first row to the day before `before`. A
/// day without a row carries the close before it.
fn filled(rows: &[(NaiveDate, f64)], before: NaiveDate) -> Result<Value> {
    let known: Vec<&(NaiveDate, f64)> = rows.iter().filter(|(day, _)| *day < before).collect();
    let (Some(first), Some(last)) = (known.first(), known.last()) else {
        return Err(ExchangeError::Data);
    };
    if (before - last.0).num_days() > STALE_DAYS {
        return Err(ExchangeError::Unavailable);
    }
    let mut candles = Vec::new();
    let mut next = known.iter().peekable();
    let mut close = first.1;
    for day in first.0.iter_days().take_while(|day| *day < before) {
        if let Some(row) = next.next_if(|row| row.0 == day) {
            close = row.1;
        }
        let opens = day.and_time(chrono::NaiveTime::MIN).and_utc();
        candles.push(json!({"t": opens.timestamp_millis(), "c": close.to_string()}));
    }
    debug_assert!(
        candles
            .iter()
            .all(|c| c["t"].as_i64().is_some_and(|t| t % DAY_MS == 0))
    );
    Ok(Value::Array(candles))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::closed_through;
    use axum::{
        Json, Router,
        extract::{Path, Query, State},
        http::StatusCode,
        routing::get,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }
    fn millis(day: NaiveDate) -> i64 {
        day.and_time(chrono::NaiveTime::MIN)
            .and_utc()
            .timestamp_millis()
    }
    /// Rising by a dollar each weekday of the sixty days before `before`,
    /// newest first, in the source's own writing.
    fn answer(before: NaiveDate, through: NaiveDate) -> Value {
        let mut rows = Vec::new();
        let mut close = 1_000.;
        for day in before
            .checked_sub_days(Days::new(DAYS))
            .unwrap()
            .iter_days()
            .take_while(|day| *day <= through)
        {
            if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                close += 1.;
                let whole = close as i64;
                rows.insert(
                    0,
                    json!({"date": day.format("%m/%d/%Y").to_string(),
                    "close": format!("${},{:03}.00", whole / 1000, whole % 1000), "volume": "1"}),
                );
            }
        }
        json!({"data":{"tradesTable":{"rows":rows}},"status":{"rCode":200}})
    }

    #[test]
    fn a_day_without_trading_carries_the_close_before_it() {
        // Tuesday 1 December 2026; Thursday the 26th was Thanksgiving.
        let before = date(2026, 12, 1);
        let mut source = answer(before, date(2026, 11, 30));
        source["data"]["tradesTable"]["rows"]
            .as_array_mut()
            .unwrap()
            .retain(|row| row["date"] != "11/26/2026");
        let read = rows(&source).unwrap();
        let candles = filled(&read, before).unwrap();
        let list = candles.as_array().unwrap();
        assert!(list.len() > 55, "{}", list.len());
        for pair in list.windows(2) {
            let t = |c: &Value| c["t"].as_i64().unwrap();
            assert_eq!(t(&pair[1]) - t(&pair[0]), DAY_MS);
        }
        let close = |day: NaiveDate| {
            let candle = list
                .iter()
                .find(|c| c["t"].as_i64() == Some(millis(day)))
                .unwrap();
            candle["c"].as_str().unwrap().parse::<f64>().unwrap()
        };
        assert_eq!(close(date(2026, 11, 26)), close(date(2026, 11, 25)));
        assert_eq!(close(date(2026, 11, 29)), close(date(2026, 11, 27)));
        assert!(close(date(2026, 11, 30)) > close(date(2026, 11, 29)));
        // Readers of a set find what they look for in it.
        assert!(closed_through(&candles, millis(before)));
    }

    #[test]
    fn old_or_unreadable_closes_are_no_closes() {
        let before = date(2026, 12, 1);
        let read = rows(&answer(before, date(2026, 11, 20))).unwrap();
        assert!(matches!(
            filled(&read, before),
            Err(ExchangeError::Unavailable)
        ));
        for empty in [
            json!({"data":null,"status":{"rCode":400}}),
            json!({"data":{"tradesTable":{"rows":[]}}}),
            json!({"data":{"tradesTable":{"rows":[{"date":"11/30/2026","close":"N/A"}]}}}),
        ] {
            assert!(matches!(rows(&empty), Err(ExchangeError::Data)), "{empty}");
        }
        // The day being decided is not over: its own row is never read.
        let today = rows(&answer(date(2026, 12, 5), date(2026, 12, 3))).unwrap();
        let candles = filled(&today, before).unwrap();
        assert_eq!(
            candles.as_array().unwrap().last().unwrap()["t"],
            millis(date(2026, 11, 30))
        );
    }

    #[test]
    fn the_weekday_before_a_day() {
        for (day, last) in [(1, 30), (2, 1), (5, 4), (6, 4), (7, 4), (8, 7)] {
            let month = if last == 30 { 11 } else { 12 };
            assert_eq!(
                last_weekday(date(2026, 12, day)),
                date(2026, month, last),
                "{day}"
            );
        }
    }

    #[derive(Default)]
    struct Source {
        asked: AtomicUsize,
        failing: std::sync::atomic::AtomicBool,
    }
    async fn serve(
        State(source): State<Arc<Source>>,
        Path(ticker): Path<String>,
        Query(query): Query<HashMap<String, String>>,
    ) -> (StatusCode, Json<Value>) {
        source.asked.fetch_add(1, Ordering::SeqCst);
        if source.failing.load(Ordering::SeqCst) {
            return (StatusCode::FORBIDDEN, Json(Value::Null));
        }
        if ticker == "NONE" {
            return (StatusCode::OK, Json(json!({"data":null})));
        }
        let to: NaiveDate = query["todate"].parse().unwrap();
        let before = to.checked_add_days(Days::new(1)).unwrap();
        (StatusCode::OK, Json(answer(before, to)))
    }
    async fn source() -> (Arc<Source>, Closes) {
        let source = Arc::new(Source::default());
        let app = Router::new()
            .route("/api/quote/{ticker}/historical", get(serve))
            .with_state(source.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let closes = Closes::at(crate::security::http_client().unwrap(), &base);
        (source, closes)
    }

    #[tokio::test]
    async fn a_day_is_asked_for_once_and_a_failing_source_is_left_alone() {
        let (source, closes) = source().await;
        let decision = millis(date(2026, 12, 1));
        for _ in 0..5 {
            assert!(closes.candles("JPM", decision).await.is_ok());
        }
        assert_eq!(source.asked.load(Ordering::SeqCst), 1);
        // An answer without rows is this share's own trouble, not the source's.
        assert!(closes.candles("NONE", decision).await.is_err());
        assert!(closes.candles("V", decision).await.is_ok());
        assert_eq!(source.asked.load(Ordering::SeqCst), 3);
        // The next day the source fails: the closes read last still answer,
        // a share never read has none, and the source is asked once.
        source.failing.store(true, Ordering::SeqCst);
        let next = millis(date(2026, 12, 2));
        assert!(closes.candles("JPM", next).await.is_ok());
        assert!(closes.candles("KO", next).await.is_err());
        assert!(closes.candles("V", next).await.is_ok());
        assert_eq!(source.asked.load(Ordering::SeqCst), 4);
        // A week later the old closes say nothing any more.
        let later = millis(date(2026, 12, 9));
        assert!(closes.candles("JPM", later).await.is_err());
        assert_eq!(source.asked.load(Ordering::SeqCst), 4);
    }
}
