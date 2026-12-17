//! Hyperliquid adapter: the market data and account reads of the service.
//! Endpoints are fixed and what is read is shared between callers.
//!
//! The half of the adapter that signs and sends orders is WITHHELD FROM THE
//! PUBLIC SOURCE (see [`crate::withheld`] and [`Client`]).
use crate::{
    closes::Closes,
    flight,
    model::{MAX_LEVERAGE, Position, Side, valid_coin},
    security::http_client,
    signing::Signer,
    state::Store,
};
use async_trait::async_trait;
use ethers_core::types::Address;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    sync::{Arc, PoisonError},
    time::Duration,
};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("Exchange unavailable")]
    Unavailable,
    #[error("Invalid exchange data")]
    Data,
    #[error("Exchange rejected action")]
    Rejected,
    #[error("Exchange rate limit")]
    RateLimited,
    #[error("Order outcome uncertain; reconciliation required")]
    Uncertain,
    #[error("Order was not filled")]
    NoFill,
    #[error("Order exceeds allocation or minimum lot")]
    Size,
    /// The price left the plan an order was made from while the order waited
    /// its turn. Nothing was sent; the next cycle plans again.
    #[error("Order plan no longer holds at the current price")]
    Stale,
    #[error("Execution cancelled")]
    Cancelled,
    #[error("Signing failed")]
    Signing,
    #[error("Persistent state unavailable")]
    State,
    /// Preparation failed before the order was sent, so nothing can have
    /// executed and there is no order to reconcile. Carries the cause.
    #[error("Order was not submitted")]
    NotSubmitted(Box<ExchangeError>),
}
impl ExchangeError {
    /// The underlying failure, for diagnostics.
    pub fn cause(&self) -> &ExchangeError {
        match self {
            Self::NotSubmitted(cause) => cause.cause(),
            error => error,
        }
    }
}
pub type Result<T> = std::result::Result<T, ExchangeError>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    #[serde(default)]
    pub market: String,
    #[serde(default)]
    pub asset: u32,
    pub sz_decimals: u32,
    pub max_leverage: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub equity: f64,
    pub available: f64,
    pub margin_used: f64,
    pub positions: Vec<Position>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderIntent {
    pub coin: String,
    pub buy: bool,
    /// Units to trade.
    pub size: f64,
    pub reduce_only: bool,
    pub leverage: u32,
    pub cloid: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fill {
    pub size: f64,
    pub price: f64,
    pub order_id: u64,
}
#[async_trait]
pub trait Exchange: Send + Sync {
    async fn prepare(&self) -> Result<()> {
        Ok(())
    }
    async fn account(&self) -> Result<Account>;
    async fn price(&self, coin: &str) -> Result<f64>;
    async fn metadata(&self, coin: &str) -> Result<Metadata>;
    async fn execute(&self, intent: &OrderIntent) -> Result<Fill>;
    async fn order_status(&self, cloid: &str) -> Result<Value>;
    /// The average price an order filled at, when the adapter can tell. Only
    /// used to describe a fill that was discovered by reconciliation.
    async fn fill_price(&self, _order_id: u64) -> Result<Option<f64>> {
        Ok(None)
    }
}
/// How long market metadata is reused, and the shortest time a settled set of
/// daily candles is.
const REFERENCE_TTL: Duration = Duration::from_secs(60);
/// Candle sets kept at once, one per market and decision day. Every coin a
/// member can have decided is a market the exchange lists (the listed assets,
/// and custom coins, at most 20 a member), and the exchange lists a few
/// hundred: this holds a day's set for every one of them with room to spare.
/// A kept set holds only what its readers take, about 10 KB, so a full cache
/// is about 5 MB. When it is full the set read least recently goes, so the
/// sets decisions read every minute are never the ones dropped.
const CANDLE_SETS: usize = 512;
/// The day's last candle is given this long to settle before a snapshot that
/// ends on it may be reused.
pub(crate) const CANDLE_SETTLE_MS: i64 = 120_000;
const DAY_MS: i64 = 86_400_000;
/// How long a settled candle set for `decision` is reused, asked at `now`
/// (both in milliseconds): until the next decision day's set has settled, so
/// a whole UTC day of decisions shares one request per market. Every reader
/// takes only the candles that closed by `decision`, and a closed candle no
/// longer changes once it has settled. A set for a day before yesterday is
/// kept the usual minute.
fn candle_lifetime(decision: i64, now: i64) -> Duration {
    let until = decision
        .saturating_add(DAY_MS)
        .saturating_add(CANDLE_SETTLE_MS);
    let left = u64::try_from(until.saturating_sub(now)).unwrap_or(0);
    Duration::from_millis(left).max(REFERENCE_TTL)
}
/// Whether a candle set holds the candle that closed at `decision`: the one
/// of the day before it. A snapshot taken before the exchange had that candle
/// is complete in every other way, and is not the set the day's decisions
/// are to be read from.
pub(crate) fn closed_through(candles: &Value, decision: i64) -> bool {
    let last = decision.checked_sub(DAY_MS);
    candles
        .as_array()
        .is_some_and(|all| all.iter().any(|candle| candle["t"].as_i64() == last))
}
/// A candle set as it is kept: each candle with only its open time `t` and
/// its close `c`, the two values every reader takes. The exchange sends ten
/// fields a candle, five times the memory for a set kept a whole day.
fn kept_candles(candles: Value) -> Value {
    match candles {
        Value::Array(list) => Value::Array(
            list.into_iter()
                .map(|c| json!({"t": c["t"], "c": c["c"]}))
                .collect(),
        ),
        other => other,
    }
}

/// A confirmed signing key is trusted this long before the exchange is asked
/// about it again.
const BINDING_TTL: Duration = Duration::from_secs(600);
/// A key the exchange said acts elsewhere is asked about again this often.
/// A member who corrects it saves it again, which asks at once; this is only
/// how soon the worker notices, and a standing mismatch must not use up the
/// lookups other accounts wait for.
const MISMATCH_RECHECK: Duration = Duration::from_secs(300);
/// The exchange weighs one `userRole` request at 60 of the 1200 units an IP
/// may spend per minute, thirty account reads' worth. However many accounts
/// there are, no more than this many are sent in any one minute.
const ROLE_LOOKUPS_PER_MINUTE: usize = 2;
const ROLE_LOOKUP_WINDOW: Duration = Duration::from_secs(60);
/// Signing keys remembered at once.
const BINDINGS: usize = 4096;
/// How long an account the exchange reported as trading from one unified
/// balance is taken to still do so. Asking costs ten account reads' worth of
/// the request allowance, and the answer only decides whether funds need
/// moving before an entry.
const UNIFIED_TTL: Duration = Duration::from_secs(600);

/// Whether a signing key trades the account whose positions are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// The key is the account's own, or the exchange has it as that account's
    /// agent.
    Confirmed,
    /// An order signed with the key lands on a different account than the one
    /// that is read: the exchange has the key as another account's agent, or
    /// as an account of its own, which a signature of its own trades.
    Mismatch,
    /// The exchange does not know the key at all. Nothing signed with it can
    /// land anywhere: the exchange rejects it, order by order, exactly as
    /// before this check existed. So the account is not refused for it.
    NotAgent,
    /// The exchange was not asked, did not answer, or was not understood.
    Unknown,
}
#[derive(Default)]
struct Bindings {
    /// The exchange's last definite answer for a signing key and an account,
    /// and when it was learned.
    known: HashMap<(Address, Address), (Binding, Instant)>,
    /// When the role lookups of the last minute were sent.
    lookups: VecDeque<Instant>,
}

/// Market-wide reads shared by every clone of an [`Info`]. Nothing that
/// belongs to one account is coalesced or kept here.
struct Shared {
    /// Mid prices by dex. Coalesced only, never stored: callers that ask at
    /// the same moment share one request, and the next caller asks again.
    mids: flight::Group<String, Result<Arc<Value>>>,
    universe: flight::Cached<String, Arc<Value>, ExchangeError>,
    dexs: flight::Cached<(), Arc<Value>, ExchangeError>,
    candles: flight::Cached<(String, i64), Arc<Value>, ExchangeError>,
    bindings: std::sync::Mutex<Bindings>,
    /// Accounts last reported as unified, and when.
    unified: std::sync::Mutex<HashMap<Address, Instant>>,
}
impl Shared {
    fn new() -> Self {
        Self {
            mids: flight::Group::new(),
            universe: flight::Cached::new(REFERENCE_TTL, 64),
            dexs: flight::Cached::new(REFERENCE_TTL, 1),
            candles: flight::Cached::new(REFERENCE_TTL, CANDLE_SETS),
            bindings: Default::default(),
            unified: Default::default(),
        }
    }
}
/// What the asset records say about prices.
struct Listed {
    /// The exchange's market of each listed asset that is not a coin of its
    /// main dex.
    markets: BTreeMap<String, String>,
    /// The ticker of each listed share whose trend is read from its closes on
    /// its own stock exchange ([`Closes`]). Such a share may have no market
    /// here at all, and then it cannot be traded.
    tickers: BTreeMap<String, String>,
}
fn listed() -> Result<Listed> {
    let assets: BTreeMap<String, Value> = serde_json::from_str(include_str!("../data/assets.json"))
        .map_err(|_| ExchangeError::Data)?;
    let named = |field: &str| {
        assets
            .iter()
            .filter_map(|(coin, asset)| Some((coin.clone(), asset[field].as_str()?.to_owned())))
            .collect::<BTreeMap<_, _>>()
    };
    Ok(Listed {
        markets: named("market"),
        tickers: named("ticker"),
    })
}
/// How many shares' closes are fetched at once when nobody waits for them.
const WARMED_AT_ONCE: usize = 3;
/// The dex of shares that have no market: the exchange has none of this name.
const NO_DEX: &str = "unlisted";
#[derive(Clone)]
pub struct Info {
    http: reqwest::Client,
    base: Arc<str>,
    markets: BTreeMap<String, String>,
    tickers: BTreeMap<String, String>,
    closes: Arc<Closes>,
    shared: Arc<Shared>,
}
impl Info {
    pub fn new(testnet: bool, overrides: Option<&str>) -> Result<Self> {
        let Listed {
            mut markets,
            tickers,
        } = listed()?;
        if let Some(raw) = overrides {
            for e in raw.split(',').filter(|s| !s.trim().is_empty()) {
                let (k, v) = e.trim().split_once('=').ok_or(ExchangeError::Data)?;
                if !valid_coin(k) {
                    return Err(ExchangeError::Data);
                }
                if v.is_empty() {
                    markets.remove(k);
                } else if valid_coin(v) && v.contains(':') {
                    markets.insert(k.into(), v.into());
                } else {
                    return Err(ExchangeError::Data);
                }
            }
        }
        let http = http_client().map_err(|_| ExchangeError::Unavailable)?;
        Ok(Self {
            closes: Arc::new(Closes::new(http.clone())),
            http,
            base: if testnet {
                "https://api.hyperliquid-testnet.xyz"
            } else {
                "https://api.hyperliquid.xyz"
            }
            .into(),
            markets,
            tickers,
            shared: Arc::new(Shared::new()),
        })
    }
    /// An adapter for an exchange API served at `base`, with no dex markets.
    /// The services use `new`; this is for a local stand-in.
    pub fn at(base: &str) -> Result<Self> {
        let http = http_client().map_err(|_| ExchangeError::Unavailable)?;
        Ok(Self {
            closes: Arc::new(Closes::at(http.clone(), base)),
            http,
            base: base.into(),
            markets: BTreeMap::new(),
            tickers: BTreeMap::new(),
            shared: Arc::new(Shared::new()),
        })
    }
    /// Fetches the closes of the listed shares for the day of `now`, a few at
    /// a time, so that no page waits for them. What is kept already is not
    /// asked for again.
    pub async fn warm(&self, now: i64) {
        let decision = now.div_euclid(DAY_MS).saturating_mul(DAY_MS);
        let mut waiting = self.tickers.values();
        let mut running = tokio::task::JoinSet::new();
        loop {
            while running.len() < WARMED_AT_ONCE {
                let Some(ticker) = waiting.next().cloned() else {
                    break;
                };
                let closes = self.closes.clone();
                running.spawn(async move {
                    let _ = closes.candles(&ticker, decision).await;
                });
            }
            if running.join_next().await.is_none() {
                return;
            }
        }
    }
    /// Whether the bot could trade `coin`: not a share that has no market.
    pub fn tradable(&self, coin: &str) -> bool {
        self.markets.contains_key(coin) || !self.tickers.contains_key(coin)
    }
    /// The exchange's market of `coin`. A share without one is given a name on
    /// a dex that does not exist, so nothing takes a coin of the same name for
    /// it. That name is made here and is in no list: what goes through the
    /// markets, as an account is read, must only ever meet real ones.
    pub fn market(&self, coin: &str) -> String {
        match self.markets.get(coin) {
            Some(market) => market.clone(),
            None if self.tickers.contains_key(coin) => format!("{NO_DEX}:{coin}"),
            None => coin.into(),
        }
    }
    /// The dexes an account's positions can be on: the exchange's main one,
    /// which has no name, and those of the configured markets. The exchange
    /// refuses a dex it does not know, and then the account cannot be read.
    fn account_dexs(&self) -> BTreeSet<String> {
        self.markets
            .values()
            .filter_map(|v| v.split_once(':').map(|(d, _)| d.into()))
            .chain(std::iter::once(String::new()))
            .collect()
    }
    pub fn app_coin(&self, market: &str) -> String {
        self.markets
            .iter()
            .find(|(_, v)| v.as_str() == market)
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| market.into())
    }
    pub async fn request(&self, body: Value) -> Result<Value> {
        let res = self
            .http
            .post(format!("{}/info", self.base))
            .json(&body)
            .send()
            .await
            .map_err(|_| ExchangeError::Unavailable)?;
        if res.status() == 429 {
            return Err(ExchangeError::RateLimited);
        }
        // The exchange failing is not the exchange refusing: a 5xx on a read
        // is an outage, and is reported and logged as one.
        if res.status().is_server_error() {
            return Err(ExchangeError::Unavailable);
        }
        if !res.status().is_success() {
            return Err(ExchangeError::Rejected);
        }
        bounded_json(res, 2_000_000).await
    }
    /// Every mid price of one dex (`None` is the main one), as the exchange
    /// reports them now. Callers that ask while a request is in flight share
    /// its answer; nothing is reused once it has arrived.
    pub async fn mids(&self, dex: Option<&str>) -> Result<Arc<Value>> {
        let key = dex.unwrap_or_default().to_owned();
        let fetch = || async {
            let mut req = json!({"type":"allMids"});
            if let Some(dex) = dex {
                req["dex"] = dex.into();
            }
            self.request(req).await.map(Arc::new)
        };
        self.shared.mids.run(key, fetch).await
    }
    pub async fn price(&self, coin: &str) -> Result<f64> {
        if !self.tradable(coin) {
            return Err(ExchangeError::Data);
        }
        let market = self.market(coin);
        let dex = market.split_once(':').map(|(dex, _)| dex);
        let values = self.mids(dex).await?;
        let value = number(&values[&market])?;
        if value <= 0. {
            return Err(ExchangeError::Data);
        }
        Ok(value)
    }
    /// The market list of one dex.
    async fn universe(&self, dex: Option<&str>) -> Result<Arc<Value>> {
        let key = dex.unwrap_or_default().to_owned();
        let fetch = || async {
            let mut req = json!({"type":"meta"});
            if let Some(dex) = dex {
                req["dex"] = dex.into();
            }
            let response = self.request(req).await?;
            non_empty(&response["universe"])?;
            Ok(Arc::new(response))
        };
        self.shared.universe.get(key, fetch).await
    }
    async fn dexs(&self) -> Result<Arc<Value>> {
        let fetch = || async {
            let list = self.request(json!({"type":"perpDexs"})).await?;
            non_empty(&list)?;
            Ok(Arc::new(list))
        };
        self.shared.dexs.get((), fetch).await
    }
    pub async fn metadata(&self, coin: &str) -> Result<Metadata> {
        if !self.tradable(coin) {
            return Err(ExchangeError::Data);
        }
        let market = self.market(coin);
        let dex = market.split_once(':').map(|(dex, _)| dex);
        let mut dex_index = None;
        if let Some(dex) = dex {
            let list = self.dexs().await?;
            let index = list
                .as_array()
                .and_then(|a| a.iter().position(|v| v["name"] == dex))
                .filter(|i| *i > 0)
                .ok_or(ExchangeError::Data)?;
            dex_index = Some(index);
        }
        let response = self.universe(dex).await?;
        let (index, m) = response["universe"]
            .as_array()
            .and_then(|a| a.iter().enumerate().find(|(_, m)| m["name"] == market))
            .ok_or(ExchangeError::Data)?;
        let decimals = m["szDecimals"]
            .as_u64()
            .filter(|n| *n <= 8)
            .ok_or(ExchangeError::Data)? as u32;
        let max = m["maxLeverage"]
            .as_u64()
            .filter(|n| *n >= 1 && *n <= u64::from(MAX_LEVERAGE))
            .ok_or(ExchangeError::Data)? as u32;
        Ok(Metadata {
            market,
            asset: asset_id(dex_index, index).ok_or(ExchangeError::Data)?,
            sz_decimals: decimals,
            max_leverage: max,
        })
    }
    /// Daily candles for the 45 days up to `decision`, each with its open
    /// time `t` and close `c` only.
    ///
    /// A settled answer is reused for the rest of the decision day (see
    /// [`candle_lifetime`]), provided it holds the candle that closed at
    /// `decision`. One that does not is what a late exchange had: it is kept
    /// the usual minute, so the exchange is asked again until the candle is
    /// there, where it used to be read all day. It may also hold the candle that opens at
    /// `decision`, which is still moving: a caller must read only the
    /// candles that closed by `decision`, as `strategy::priced_context` does.
    /// Anything that needs today's moving candle or a live price asks
    /// elsewhere ([`Info::price`]).
    pub async fn candles(&self, coin: &str, decision: i64) -> Result<Arc<Value>> {
        let Some(ticker) = self.tickers.get(coin) else {
            return self.market_candles(coin, decision).await;
        };
        match self.closes.candles(ticker, decision).await {
            Ok(closes) => Ok(closes),
            // Its market here says about the same, where there is one.
            Err(_) if self.tradable(coin) => self.market_candles(coin, decision).await,
            Err(error) => Err(error),
        }
    }
    async fn market_candles(&self, coin: &str, decision: i64) -> Result<Arc<Value>> {
        let market = self.market(coin);
        let start = decision.saturating_sub(45 * DAY_MS);
        let fetch = || async {
            let candles = self.request(json!({"type":"candleSnapshot","req":{"coin":market,"interval":"1d","startTime":start,"endTime":decision}})).await?;
            non_empty(&candles)?;
            Ok(Arc::new(kept_candles(candles)))
        };
        // Right after `decision` the candle that ends there may still be
        // settling at the exchange: such an answer is used once, not kept.
        let now = chrono::Utc::now().timestamp_millis();
        if now.saturating_sub(decision) < CANDLE_SETTLE_MS {
            return fetch().await;
        }
        let key = (market.clone(), decision);
        let whole_day = candle_lifetime(decision, now);
        let lifetime = |set: &Arc<Value>| {
            if closed_through(set, decision) {
                whole_day
            } else {
                REFERENCE_TTL
            }
        };
        self.shared.candles.get_judged(key, lifetime, fetch).await
    }
    /// Whether `signer` trades `account`. A key that is not the account's own
    /// is looked up at the exchange, which is asked sparingly:
    ///
    /// - a confirmation, or the answer that the key is nobody's agent, is
    ///   remembered for ten minutes;
    /// - a mismatch is asked about again after a minute, and stands until the
    ///   exchange gives a different answer. A lookup that fails, or cannot be
    ///   afforded yet, proves nothing and so does not lift it;
    /// - anything else is `Unknown` and is asked again on the next call, as
    ///   far as the per-minute allowance goes.
    pub async fn binding(&self, signer: Address, account: Address) -> Binding {
        self.look_up_binding(signer, account, false).await
    }
    /// The exchange's answer as of now, for the moment a member saves a key or
    /// switches the bot on. What was learned earlier is not reused, because
    /// the member may have approved the key since. Only a mismatch stands if
    /// the exchange cannot be asked right now. The per-minute allowance still
    /// holds: past it the answer is `Unknown`.
    pub async fn binding_now(&self, signer: Address, account: Address) -> Binding {
        self.look_up_binding(signer, account, true).await
    }
    async fn look_up_binding(&self, signer: Address, account: Address, now_only: bool) -> Binding {
        if signer == account {
            return Binding::Confirmed;
        }
        let pair = (signer, account);
        let unverified = {
            let mut bindings = self.bindings();
            let now = Instant::now();
            let unverified = match bindings.known.get(&pair) {
                Some((Binding::Mismatch, at))
                    if !now_only && now.duration_since(*at) < MISMATCH_RECHECK =>
                {
                    return Binding::Mismatch;
                }
                Some((Binding::Mismatch, _)) => Binding::Mismatch,
                Some((answer, at)) if !now_only && now.duration_since(*at) < BINDING_TTL => {
                    return *answer;
                }
                _ => Binding::Unknown,
            };
            let sent = &mut bindings.lookups;
            while sent
                .front()
                .is_some_and(|at| now.duration_since(*at) >= ROLE_LOOKUP_WINDOW)
            {
                sent.pop_front();
            }
            if sent.len() >= ROLE_LOOKUPS_PER_MINUTE {
                return unverified;
            }
            sent.push_back(now);
            unverified
        };
        let answer = self.role_binding(signer, account).await;
        if answer == Binding::Unknown {
            return unverified;
        }
        if answer == Binding::NotAgent {
            // Said once each time it is learned, and without the addresses.
            tracing::warn!(
                target: "astradia::exchange",
                error_code = "signing_key_not_an_agent",
                "The exchange does not list an account's signing key as an agent; the account is still traded"
            );
        }
        let mut bindings = self.bindings();
        let now = Instant::now();
        if bindings.known.len() >= BINDINGS && !bindings.known.contains_key(&pair) {
            let useful = |(answer, at): &(Binding, Instant)| {
                *answer == Binding::Mismatch || now.duration_since(*at) < BINDING_TTL
            };
            bindings.known.retain(|_, answer| useful(answer));
            if bindings.known.len() >= BINDINGS {
                bindings.known.clear();
            }
        }
        bindings.known.insert(pair, (answer, now));
        answer
    }
    /// Whether `account` trades from one unified balance (or with portfolio
    /// margin). A yes is remembered for ten minutes; anything else is asked
    /// again every time, so an account that still needs funds moved is never
    /// read from memory.
    async fn unified(&self, account: Address) -> Result<bool> {
        let known = |unified: &HashMap<Address, Instant>| {
            unified
                .get(&account)
                .is_some_and(|at| at.elapsed() < UNIFIED_TTL)
        };
        let remembered = self.shared.unified.lock();
        if known(&remembered.unwrap_or_else(PoisonError::into_inner)) {
            return Ok(true);
        }
        let abstraction = self
            .request(json!({"type":"userAbstraction","user":format!("{account:#x}")}))
            .await?;
        let unified = matches!(
            abstraction.as_str(),
            Some("unifiedAccount" | "portfolioMargin")
        );
        if unified {
            let remembered = self.shared.unified.lock();
            let mut remembered = remembered.unwrap_or_else(PoisonError::into_inner);
            if remembered.len() >= BINDINGS {
                remembered.retain(|_, at| at.elapsed() < UNIFIED_TTL);
            }
            if remembered.len() >= BINDINGS {
                remembered.clear();
            }
            remembered.insert(account, Instant::now());
        }
        Ok(unified)
    }
    /// The map is only locked to look an answer up or to store one, so a
    /// poisoned lock still guards consistent data.
    fn bindings(&self) -> std::sync::MutexGuard<'_, Bindings> {
        let bindings = self.shared.bindings.lock();
        bindings.unwrap_or_else(PoisonError::into_inner)
    }
    /// What the exchange says `signer` is, read as a verdict on `account`.
    async fn role_binding(&self, signer: Address, account: Address) -> Binding {
        let request = json!({"type":"userRole","user":format!("{signer:#x}")});
        let Ok(answer) = self.request(request).await else {
            return Binding::Unknown;
        };
        match answer["role"].as_str() {
            Some("agent") => {
                let acts_for = answer["data"]["user"].as_str();
                match acts_for.and_then(|user| user.parse::<Address>().ok()) {
                    Some(user) if user == account => Binding::Confirmed,
                    Some(_) => Binding::Mismatch,
                    None => Binding::Unknown,
                }
            }
            // An account of its own. What it signs trades that account, and
            // this is only reached when it is not the account that is read.
            // (Of 1,665 API wallets of the exchange's busiest accounts looked
            // at in November 2026, none held funds of its own, so an approved
            // agent is not reported this way in practice.)
            Some("user") => Binding::Mismatch,
            // An address the exchange has never seen, or a kind that has no
            // key to sign with. Nothing it signs is accepted.
            Some("vault" | "subAccount" | "missing") => Binding::NotAgent,
            _ => Binding::Unknown,
        }
    }
    pub async fn snapshot(&self, user: Address) -> Result<Account> {
        let user = format!("{user:#x}");
        let mut account = Account::default();
        let mut withdrawable = 0.;
        for dex in self.account_dexs() {
            let mut req = json!({"type":"clearinghouseState","user":user});
            if !dex.is_empty() {
                req["dex"] = dex.clone().into();
            }
            let s = self.request(req).await?;
            account.equity += number(&s["marginSummary"]["accountValue"])?;
            account.margin_used += number(&s["marginSummary"]["totalMarginUsed"])?;
            if dex.is_empty() {
                withdrawable = number(&s["withdrawable"])?;
            }
            for item in s["assetPositions"].as_array().ok_or(ExchangeError::Data)? {
                let p = &item["position"];
                let size = number(&p["szi"])?;
                if size == 0. {
                    continue;
                }
                let name = p["coin"].as_str().ok_or(ExchangeError::Data)?;
                let market = if dex.is_empty() || name.contains(':') {
                    name.into()
                } else {
                    format!("{dex}:{name}")
                };
                let entry = number(&p["entryPx"])?;
                let lev = number(&p["leverage"]["value"])?;
                if entry <= 0. || lev < 1. {
                    return Err(ExchangeError::Data);
                }
                account.positions.push(Position {
                    coin: self.app_coin(&market),
                    side: if size > 0. { Side::Long } else { Side::Short },
                    size: size.abs(),
                    entry_price: entry,
                    leverage: lev,
                });
            }
        }
        let spot = self
            .request(json!({"type":"spotClearinghouseState","user":user}))
            .await?;
        let mut free = 0.;
        for b in spot["balances"].as_array().ok_or(ExchangeError::Data)? {
            if b["coin"] == "USDC" {
                free = (number(&b["total"])? - number(&b["hold"])?).max(0.);
                break;
            }
        }
        account.equity += free;
        account.available = ((withdrawable + free) * 0.95).max(0.);
        if !account.equity.is_finite() || !account.margin_used.is_finite() {
            return Err(ExchangeError::Data);
        }
        Ok(account)
    }
}
/// The client that signs and sends what changes an account: orders,
/// leverage, and transfers between the account's own balances.
///
/// WITHHELD FROM THE PUBLIC SOURCE (see [`crate::withheld`]). It can be built
/// and it reads an account, a price and a market as [`Info`] does; everything
/// that would be signed and sent is refused, so nothing in the public source
/// places an order.
pub struct Client {
    pub info: Info,
    account: Address,
}
impl Client {
    pub fn new(
        info: Info,
        _signer: Arc<dyn Signer>,
        account: Address,
        _store: Arc<dyn Store>,
        _testnet: bool,
        _cancel: CancellationToken,
    ) -> Self {
        Self { info, account }
    }
    pub fn for_emergency(self, _command_id: String) -> Self {
        self
    }
    pub async fn transfer(&self, _amount: f64, _to_perp: bool) -> Result<()> {
        Err(ExchangeError::Unavailable)
    }
    pub async fn ensure_funding(&self) -> Result<()> {
        Err(ExchangeError::Unavailable)
    }
    pub async fn unify_account(&self) -> Result<()> {
        Err(ExchangeError::Unavailable)
    }
}
#[async_trait]
impl Exchange for Client {
    async fn account(&self) -> Result<Account> {
        self.info.snapshot(self.account).await
    }
    async fn price(&self, c: &str) -> Result<f64> {
        self.info.price(c).await
    }
    async fn metadata(&self, c: &str) -> Result<Metadata> {
        self.info.metadata(c).await
    }
    async fn order_status(&self, cloid: &str) -> Result<Value> {
        self.info
            .request(json!({"type":"orderStatus","user":format!("{:#x}",self.account),"oid":cloid}))
            .await
    }
    async fn execute(&self, _intent: &OrderIntent) -> Result<Fill> {
        Err(ExchangeError::NotSubmitted(Box::new(
            ExchangeError::Unavailable,
        )))
    }
}
/// Only a list with something in it is kept for other callers. Anything else
/// is an error to the caller that got it, and is asked for again.
fn non_empty(list: &Value) -> Result<()> {
    if list.as_array().is_none_or(Vec::is_empty) {
        return Err(ExchangeError::Data);
    }
    Ok(())
}
/// The exchange's number for a perp: its index in its dex's universe, plus
/// 100_000 + 10_000 × the dex's index for a builder-deployed dex. Both indices
/// are positions in the exchange's answer, so the arithmetic is checked: an
/// asset number that does not fit is refused, never wrapped into another
/// asset's number.
fn asset_id(dex: Option<usize>, index: usize) -> Option<u32> {
    let base = match dex {
        None => 0,
        Some(dex) => u32::try_from(dex)
            .ok()?
            .checked_mul(10_000)?
            .checked_add(100_000)?,
    };
    base.checked_add(u32::try_from(index).ok()?)
}
pub fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .filter(|n| n.is_finite())
        .ok_or(ExchangeError::Data)
}
pub async fn bounded_json(mut response: reqwest::Response, max: usize) -> Result<Value> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ExchangeError::Unavailable)?
    {
        if bytes.len() + chunk.len() > max {
            return Err(ExchangeError::Data);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| ExchangeError::Data)
}
#[cfg(test)]
mod cutover_tests {
    use super::*;
    #[test]
    fn asset_numbers_are_checked_never_wrapped() {
        // The numbers the exchange uses, unchanged.
        assert_eq!(asset_id(None, 0), Some(0));
        assert_eq!(asset_id(None, 187), Some(187));
        assert_eq!(asset_id(Some(1), 0), Some(110_000));
        assert_eq!(asset_id(Some(2), 37), Some(120_037));
        // The largest that fit, and the first that do not.
        assert_eq!(asset_id(Some(429_486), 7_295), Some(u32::MAX));
        assert_eq!(asset_id(Some(429_486), 7_296), None);
        assert_eq!(asset_id(Some(429_487), 0), None);
        assert_eq!(asset_id(None, u32::MAX as usize), Some(u32::MAX));
        assert_eq!(asset_id(None, u32::MAX as usize + 1), None);
        assert_eq!(asset_id(Some(usize::MAX), 0), None);
    }
    #[test]
    fn listed_markets_off_the_main_exchange_are_mapped() {
        let Ok(info) = Info::new(false, None) else {
            panic!("the default markets are valid");
        };
        for (coin, market) in [
            ("GOLD", "xyz:GOLD"),
            ("OIL", "xyz:CL"),
            ("SP500", "xyz:SP500"),
            ("NASDAQ", "xyz:XYZ100"),
            ("PLTR", "xyz:PLTR"),
            ("ANT", "xyz:ANT"),
            ("NVDA", "xyz:NVDA"),
            ("SKHY", "xyz:SKHY"),
            // The exchange's Nikkei 225 market.
            ("NIKKEI", "xyz:JP225"),
        ] {
            assert_eq!(info.market(coin), market);
            assert_eq!(info.app_coin(market), coin);
        }
        // A coin of the main exchange is its own market.
        assert_eq!(info.market("BTC"), "BTC");
    }
    /// Every account is read from each of these, and one the exchange does
    /// not know makes the whole account unreadable.
    #[test]
    fn an_account_is_read_from_the_exchanges_own_dexes_only() {
        let Ok(info) = Info::new(false, None) else {
            panic!("the asset records are valid");
        };
        let dexs = info.account_dexs();
        assert_eq!(
            dexs.iter().map(String::as_str).collect::<Vec<_>>(),
            ["", "xyz"]
        );
    }
    #[test]
    fn a_market_belongs_to_one_asset() {
        let Ok(Listed { markets, tickers }) = listed() else {
            panic!("the asset records are valid");
        };
        let named: std::collections::BTreeSet<_> = markets.values().collect();
        assert_eq!(named.len(), markets.len());
        for (coin, market) in &markets {
            assert!(valid_coin(coin) && !coin.contains(':'), "{coin}");
            assert!(valid_coin(market) && market.contains(':'), "{market}");
        }
        for ticker in tickers.values() {
            assert!(
                ticker.bytes().all(|b| b.is_ascii_uppercase() || b == b'.'),
                "{ticker}"
            );
        }
    }
    /// A share without a market is read and never traded, whatever coin of the
    /// same name the exchange may list one day.
    #[tokio::test]
    async fn a_share_without_a_market_cannot_be_traded() {
        let Ok(info) = Info::new(false, None) else {
            panic!("the asset records are valid");
        };
        assert!(info.tradable("BTC") && info.tradable("GOLD") && info.tradable("NVDA"));
        assert!(!info.tradable("V") && !info.tradable("JPM"));
        assert_eq!(info.market("V"), "unlisted:V");
        assert!(matches!(info.price("V").await, Err(ExchangeError::Data)));
        assert!(matches!(info.metadata("V").await, Err(ExchangeError::Data)));
    }
    /// A share's trend is read from its closes. Without them its market here
    /// stands in, and a share without a market has no prices.
    #[tokio::test]
    async fn a_share_is_read_from_its_closes_before_its_market() {
        use axum::{Json, Router, extract::State, http::StatusCode, routing};
        use std::sync::atomic::{AtomicBool, Ordering};
        const DECISION: i64 = 1_796_083_200_000; // 1 December 2026
        let failing = Arc::new(AtomicBool::new(false));
        let app = Router::new()
            .route(
                "/info",
                routing::post(|| async {
                    let candles: Vec<Value> = (1..=40)
                        .map(|back| json!({"t": DECISION - back * DAY_MS, "c": "1"}))
                        .collect();
                    Json(json!(candles))
                }),
            )
            .route(
                "/api/quote/{ticker}/historical",
                routing::get(|State(failing): State<Arc<AtomicBool>>| async move {
                    if failing.load(Ordering::SeqCst) {
                        return (StatusCode::FORBIDDEN, Json(Value::Null));
                    }
                    let rows = json!([{"date":"11/30/2026","close":"$2.00"}]);
                    (
                        StatusCode::OK,
                        Json(json!({"data":{"tradesTable":{"rows":rows}}})),
                    )
                }),
            )
            .with_state(failing.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let with_shares = || {
            let mut info = Info::at(&base).unwrap();
            info.markets.insert("NVDA".into(), "xyz:NVDA".into());
            info.tickers.insert("NVDA".into(), "NVDA".into());
            info.tickers.insert("V".into(), "V".into());
            info
        };
        let close = |set: Result<Arc<Value>>| set.ok()?[0]["c"].as_str().map(str::to_owned);
        let info = with_shares();
        assert!(info.tradable("NVDA") && !info.tradable("V"));
        for (coin, read) in [("NVDA", "2"), ("V", "2"), ("BTC", "1")] {
            assert_eq!(
                close(info.candles(coin, DECISION).await).as_deref(),
                Some(read),
                "{coin}"
            );
        }
        // What was fetched before anybody asked is there when the source fails.
        let warmed = with_shares();
        warmed.warm(DECISION + 5).await;
        failing.store(true, Ordering::SeqCst);
        assert_eq!(
            close(warmed.candles("V", DECISION).await).as_deref(),
            Some("2")
        );
        let info = with_shares();
        assert_eq!(
            close(info.candles("NVDA", DECISION).await).as_deref(),
            Some("1")
        );
        assert_eq!(close(info.candles("V", DECISION).await), None);
        assert_eq!(
            close(info.candles("BTC", DECISION).await).as_deref(),
            Some("1")
        );
    }
}
#[cfg(test)]
mod shared_read_tests {
    use super::*;
    use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    /// A stand-in exchange that counts what it is asked, by request type and
    /// dex, and can be made slow or made to fail.
    #[derive(Default)]
    struct Upstream {
        asked: std::sync::Mutex<BTreeMap<String, usize>>,
        delay_ms: AtomicU64,
        failing: AtomicBool,
        /// The last closed candle is the one before the one asked for.
        behind: AtomicBool,
    }
    impl Upstream {
        fn asked(&self, request: &str) -> usize {
            let asked = self.asked.lock().unwrap();
            asked.get(request).copied().unwrap_or(0)
        }
    }
    async fn answer(
        State(upstream): State<Arc<Upstream>>,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        let kind = body["type"].as_str().unwrap_or_default().to_owned();
        let request = match body["dex"].as_str() {
            Some(dex) => format!("{kind}:{dex}"),
            None => kind.clone(),
        };
        *upstream.asked.lock().unwrap().entry(request).or_default() += 1;
        let delay = upstream.delay_ms.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_millis(delay)).await;
        if upstream.failing.load(Ordering::Relaxed) {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(Value::Null));
        }
        let market = |name: &str| json!({"name":name,"szDecimals":2,"maxLeverage":10});
        let answer = match (kind.as_str(), body["dex"].as_str()) {
            ("allMids", None) => json!({"BTC":"100","ETH":"50"}),
            ("allMids", Some(_)) => json!({"xyz:GOLD":"2000"}),
            ("meta", None) => json!({"universe":[market("BTC"),market("ETH")]}),
            ("meta", Some(_)) => json!({"universe":[market("xyz:SILVER"),market("xyz:GOLD")]}),
            ("perpDexs", _) => json!([null, {"name":"other"}, {"name":"xyz"}]),
            // The candle that closed at the end asked for, with every field
            // the exchange sends; from an exchange that is behind, the one
            // before it.
            ("candleSnapshot", _) => {
                let end = body["req"]["endTime"].as_i64().unwrap_or(0);
                let days = if upstream.behind.load(Ordering::Relaxed) {
                    2
                } else {
                    1
                };
                let t = end.saturating_sub(days * DAY_MS);
                json!([{"t":t,"T":t.saturating_add(86_399_999),"s":"BTC","i":"1d","o":"1","c":"1","h":"1","l":"1","v":"0","n":1}])
            }
            ("clearinghouseState", None | Some("xyz" | "other")) => {
                json!({"marginSummary":{"accountValue":"0","totalMarginUsed":"0"},"withdrawable":"0","assetPositions":[]})
            }
            // So the exchange answers for a dex it does not know.
            ("clearinghouseState", Some(_)) => {
                return (StatusCode::INTERNAL_SERVER_ERROR, Json(Value::Null));
            }
            ("spotClearinghouseState", _) => json!({"balances":[]}),
            _ => Value::Null,
        };
        (StatusCode::OK, Json(answer))
    }
    async fn upstream() -> (Info, Arc<Upstream>) {
        let upstream = Arc::new(Upstream::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = Router::new()
            .route("/info", post(answer))
            .with_state(upstream.clone());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        let info = Info {
            markets: BTreeMap::from([("GOLD".into(), "xyz:GOLD".into())]),
            // A share the exchange has no market of.
            tickers: BTreeMap::from([("V".into(), "V".into())]),
            ..Info::at(&base).unwrap()
        };
        (info, upstream)
    }
    /// Moves the clock the caches read, without waiting.
    async fn later(by: Duration) {
        tokio::time::pause();
        tokio::time::advance(by).await;
        tokio::time::resume();
    }

    #[tokio::test]
    async fn concurrent_price_lookups_share_one_request_and_the_next_lookup_asks_again() {
        let (info, upstream) = upstream().await;
        upstream.delay_ms.store(150, Ordering::Relaxed);
        let mut lookups = tokio::task::JoinSet::new();
        for caller in 0..12 {
            // Clones of the adapter, as each account's client holds one.
            let info = info.clone();
            let coin = if caller % 2 == 0 { "BTC" } else { "ETH" };
            lookups.spawn(async move { (coin, info.price(coin).await) });
        }
        while let Some(lookup) = lookups.join_next().await {
            let (coin, price) = lookup.unwrap();
            assert_eq!(price.unwrap(), if coin == "BTC" { 100. } else { 50. });
        }
        assert_eq!(upstream.asked("allMids"), 1);
        // Nothing is kept: a price asked for later is fetched again.
        upstream.delay_ms.store(0, Ordering::Relaxed);
        assert_eq!(info.price("BTC").await.unwrap(), 100.);
        assert_eq!(info.price("ETH").await.unwrap(), 50.);
        assert_eq!(upstream.asked("allMids"), 3);
        // Another dex is another request.
        assert_eq!(info.price("GOLD").await.unwrap(), 2000.);
        assert_eq!(upstream.asked("allMids:xyz"), 1);
        assert_eq!(upstream.asked("allMids"), 3);
    }

    #[tokio::test]
    async fn metadata_is_reused_for_a_minute_and_then_fetched_again() {
        let (info, upstream) = upstream().await;
        assert_eq!(info.metadata("BTC").await.unwrap().asset, 0);
        assert_eq!(info.metadata("ETH").await.unwrap().asset, 1);
        assert_eq!(info.clone().metadata("BTC").await.unwrap().sz_decimals, 2);
        assert_eq!(upstream.asked("meta"), 1);
        // A dex market also needs the dex list; both are kept the same way.
        for _ in 0..2 {
            let gold = info.metadata("GOLD").await.unwrap();
            assert_eq!((gold.market.as_str(), gold.asset), ("xyz:GOLD", 120_001));
        }
        assert_eq!(upstream.asked("perpDexs"), 1);
        assert_eq!(upstream.asked("meta:xyz"), 1);

        later(REFERENCE_TTL - Duration::from_secs(1)).await;
        info.metadata("BTC").await.unwrap();
        info.metadata("GOLD").await.unwrap();
        assert_eq!(upstream.asked("meta"), 1);
        assert_eq!(upstream.asked("perpDexs"), 1);

        later(Duration::from_secs(2)).await;
        info.metadata("BTC").await.unwrap();
        info.metadata("GOLD").await.unwrap();
        assert_eq!(upstream.asked("meta"), 2);
        assert_eq!(upstream.asked("perpDexs"), 2);
        assert_eq!(upstream.asked("meta:xyz"), 2);
    }

    #[tokio::test]
    async fn an_upstream_failure_is_never_kept() {
        let (info, upstream) = upstream().await;
        let settled = chrono::Utc::now().timestamp_millis() - 3_600_000;
        upstream.failing.store(true, Ordering::Relaxed);
        for _ in 0..2 {
            // A server error is an outage, not a refusal.
            assert!(matches!(
                info.metadata("BTC").await,
                Err(ExchangeError::Unavailable)
            ));
        }
        assert!(info.metadata("GOLD").await.is_err());
        assert!(info.price("BTC").await.is_err());
        assert!(info.candles("BTC", settled).await.is_err());
        // Each failed lookup went upstream, and so does the one that works.
        assert_eq!(upstream.asked("meta"), 2);
        upstream.failing.store(false, Ordering::Relaxed);
        assert_eq!(info.metadata("BTC").await.unwrap().max_leverage, 10);
        assert_eq!(info.metadata("GOLD").await.unwrap().asset, 120_001);
        assert_eq!(info.price("BTC").await.unwrap(), 100.);
        assert!(info.candles("BTC", settled).await.unwrap().is_array());
        assert_eq!(upstream.asked("meta"), 3);
        assert_eq!(upstream.asked("perpDexs"), 2);
        assert_eq!(upstream.asked("candleSnapshot"), 2);
    }

    #[tokio::test]
    async fn settled_candles_are_reused_by_market_and_decision_and_unsettled_ones_are_not() {
        let (info, upstream) = upstream().await;
        let now = chrono::Utc::now().timestamp_millis();
        let settled = now - 3_600_000;
        for _ in 0..3 {
            info.candles("BTC", settled).await.unwrap();
        }
        assert_eq!(upstream.asked("candleSnapshot"), 1);
        info.candles("ETH", settled).await.unwrap();
        info.candles("BTC", settled - 86_400_000).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 3);
        // A snapshot that ends this moment may not hold its last candle's
        // final close yet, so every caller gets a fresh one.
        for _ in 0..2 {
            info.candles("BTC", now).await.unwrap();
        }
        assert_eq!(upstream.asked("candleSnapshot"), 5);
    }

    /// Full, the candle cache drops the set read least recently and keeps
    /// the ones decisions read every minute. It used to drop every set at
    /// once, sending every decision back to the exchange in one burst.
    #[tokio::test]
    async fn a_full_candle_cache_drops_the_set_read_least_recently_not_every_set() {
        let (info, upstream) = upstream().await;
        let decision = chrono::Utc::now().timestamp_millis() - 3_600_000;
        // A kept set holds when each candle opens and its close, and nothing
        // else the exchange sent.
        let btc = info.candles("BTC", decision).await.unwrap();
        assert_eq!(*btc, json!([{"t": decision - DAY_MS, "c": "1"}]));
        // More markets than the cache holds, while BTC is read all along.
        let markets = CANDLE_SETS + 100;
        for market in 0..markets {
            info.candles(&format!("M{market}"), decision).await.unwrap();
            if market % 50 == 0 {
                info.candles("BTC", decision).await.unwrap();
            }
        }
        // Each market was asked for once, BTC included: nothing was dropped
        // and asked for again.
        assert_eq!(upstream.asked("candleSnapshot"), 1 + markets);
        // Room was made by the sets read least recently: the first markets.
        info.candles("BTC", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 1 + markets);
        info.candles("M1", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 2 + markets);
        // Times at the edge of the range overflow nothing.
        assert_eq!(
            candle_lifetime(i64::MAX, i64::MIN),
            Duration::from_millis(u64::MAX >> 1)
        );
        assert_eq!(candle_lifetime(i64::MIN, i64::MAX), REFERENCE_TTL);
        assert!(info.candles("BTC", i64::MIN).await.is_ok());
    }

    #[tokio::test]
    async fn a_set_without_the_days_last_candle_is_asked_for_again_each_minute() {
        let (info, upstream) = upstream().await;
        let decision = chrono::Utc::now().timestamp_millis() - 3_600_000;
        // An hour after the day began the exchange still has no candle for
        // the day before: the set is read, and is not the day's.
        upstream.behind.store(true, Ordering::Relaxed);
        let late = info.candles("BTC", decision).await.unwrap();
        assert!(!closed_through(&late, decision));
        // Every caller of the same minute shares it...
        info.candles("BTC", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 1);
        // ...and a minute on the exchange is asked again. It used to be
        // read until the next day.
        later(REFERENCE_TTL + Duration::from_secs(1)).await;
        info.candles("BTC", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 2);
        // The candle has arrived: this set is the day's, and is kept.
        upstream.behind.store(false, Ordering::Relaxed);
        later(REFERENCE_TTL + Duration::from_secs(1)).await;
        let whole = info.candles("BTC", decision).await.unwrap();
        assert!(closed_through(&whole, decision));
        assert_eq!(upstream.asked("candleSnapshot"), 3);
        for _ in 0..3 {
            later(REFERENCE_TTL + Duration::from_secs(1)).await;
            info.candles("BTC", decision).await.unwrap();
        }
        assert_eq!(upstream.asked("candleSnapshot"), 3);
        // A set with no candles, or none that names its day, holds nothing.
        assert!(!closed_through(&json!([]), decision));
        assert!(!closed_through(&json!({"t": decision - DAY_MS}), decision));
        assert!(!closed_through(&json!([{"t": decision}]), decision));
        assert!(!closed_through(&json!([{"t": 0}]), i64::MIN));
    }

    #[tokio::test]
    async fn a_settled_candle_set_lasts_until_the_next_days_set_has_settled() {
        let (info, upstream) = upstream().await;
        let now = chrono::Utc::now().timestamp_millis();
        // A decision an hour ago: its set is good until a day after it, plus
        // the time the next day's last candle is given to settle.
        let decision = now - 3_600_000;
        let left = Duration::from_millis((decision + DAY_MS + CANDLE_SETTLE_MS - now) as u64);
        info.candles("BTC", decision).await.unwrap();
        // Every minute of the day reuses it; it used to be asked for again
        // a minute later, at every new decision minute.
        for _ in 0..3 {
            later(REFERENCE_TTL + Duration::from_secs(1)).await;
            info.candles("BTC", decision).await.unwrap();
        }
        assert_eq!(upstream.asked("candleSnapshot"), 1);
        later(left - 3 * (REFERENCE_TTL + Duration::from_secs(1)) - Duration::from_secs(5)).await;
        info.candles("BTC", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 1);
        later(Duration::from_secs(10)).await;
        info.candles("BTC", decision).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 2);
        // A set for a day long past is kept the usual minute.
        let old = decision - 3 * DAY_MS;
        info.candles("ETH", old).await.unwrap();
        info.candles("ETH", old).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 3);
        later(REFERENCE_TTL + Duration::from_secs(1)).await;
        info.candles("ETH", old).await.unwrap();
        assert_eq!(upstream.asked("candleSnapshot"), 4);
        // Shortly before midnight, the day's set is kept just past the
        // moment the next day's set settles, and never less than a minute.
        let midnight = 40 * DAY_MS;
        assert_eq!(
            candle_lifetime(midnight - DAY_MS, midnight - 30_000),
            Duration::from_millis(30_000 + CANDLE_SETTLE_MS as u64)
        );
        assert_eq!(
            candle_lifetime(midnight - DAY_MS, midnight + CANDLE_SETTLE_MS - 1),
            REFERENCE_TTL
        );
        assert_eq!(
            candle_lifetime(midnight, midnight + CANDLE_SETTLE_MS),
            Duration::from_millis(DAY_MS as u64)
        );
    }

    #[tokio::test]
    async fn account_reads_are_never_shared_or_kept() {
        let (info, upstream) = upstream().await;
        upstream.delay_ms.store(100, Ordering::Relaxed);
        let user = Address::repeat_byte(7);
        let mut reads = tokio::task::JoinSet::new();
        for _ in 0..3 {
            let info = info.clone();
            reads.spawn(async move { info.snapshot(user).await });
        }
        while let Some(read) = reads.join_next().await {
            read.unwrap().unwrap();
        }
        info.snapshot(user).await.unwrap();
        // One state per dex of the configured markets, and one spot balance.
        assert_eq!(upstream.asked("clearinghouseState"), 4);
        assert_eq!(upstream.asked("clearinghouseState:xyz"), 4);
        assert_eq!(upstream.asked("spotClearinghouseState"), 4);
    }
}
#[cfg(test)]
mod binding_tests {
    use super::*;
    use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// A stand-in exchange that answers role lookups from a script.
    #[derive(Default)]
    struct Roles {
        answers: std::sync::Mutex<BTreeMap<String, Value>>,
        failing: AtomicBool,
        asked: AtomicUsize,
    }
    impl Roles {
        fn says(&self, signer: Address, answer: Value) {
            let mut answers = self.answers.lock().unwrap();
            answers.insert(format!("{signer:#x}"), answer);
        }
        fn asked(&self) -> usize {
            self.asked.load(Ordering::Relaxed)
        }
    }
    async fn answer(
        State(roles): State<Arc<Roles>>,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        assert_eq!(body["type"], "userRole");
        roles.asked.fetch_add(1, Ordering::Relaxed);
        if roles.failing.load(Ordering::Relaxed) {
            return (StatusCode::TOO_MANY_REQUESTS, Json(Value::Null));
        }
        let answers = roles.answers.lock().unwrap();
        let known = answers.get(body["user"].as_str().unwrap()).cloned();
        (
            StatusCode::OK,
            Json(known.unwrap_or(json!({"role":"missing"}))),
        )
    }
    async fn exchange() -> (Info, Arc<Roles>) {
        let roles = Arc::new(Roles::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = Router::new()
            .route("/info", post(answer))
            .with_state(roles.clone());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        (Info::at(&base).unwrap(), roles)
    }
    async fn later(by: Duration) {
        tokio::time::pause();
        tokio::time::advance(by).await;
        tokio::time::resume();
    }
    fn agent_of(user: Address) -> Value {
        json!({"role":"agent","data":{"user":format!("{user:#x}")}})
    }
    const SIGNER: Address = Address::repeat_byte(0x51);
    const ACCOUNT: Address = Address::repeat_byte(0xac);
    const OTHER: Address = Address::repeat_byte(0x07);
    /// The verdict a fresh adapter reaches from one answer of the exchange.
    async fn verdict(role: Value) -> Binding {
        let (info, roles) = exchange().await;
        roles.says(SIGNER, role);
        info.binding(SIGNER, ACCOUNT).await
    }

    #[tokio::test]
    async fn a_key_that_is_the_account_itself_is_confirmed_without_asking() {
        let (info, roles) = exchange().await;
        // Whatever the exchange would say: it is never asked.
        roles.says(ACCOUNT, agent_of(OTHER));
        for _ in 0..3 {
            assert_eq!(info.binding(ACCOUNT, ACCOUNT).await, Binding::Confirmed);
        }
        assert_eq!(roles.asked(), 0);
    }

    #[tokio::test]
    async fn an_agent_of_the_account_is_confirmed_and_remembered_for_ten_minutes() {
        let (info, roles) = exchange().await;
        // Addresses match by value, however the exchange spells them.
        let spelled = format!("{ACCOUNT:#x}").to_uppercase().replace("0X", "0x");
        roles.says(SIGNER, json!({"role":"agent","data":{"user":spelled}}));
        for _ in 0..3 {
            assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        }
        // Clones of the adapter remember together.
        assert_eq!(
            info.clone().binding(SIGNER, ACCOUNT).await,
            Binding::Confirmed
        );
        assert_eq!(roles.asked(), 1);
        later(BINDING_TTL - Duration::from_secs(1)).await;
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 1);
        // After that the exchange is asked again, and its new answer counts.
        roles.says(SIGNER, agent_of(OTHER));
        later(Duration::from_secs(2)).await;
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), 2);
        // What is known of a key with one account says nothing of another.
        later(ROLE_LOOKUP_WINDOW).await;
        assert_eq!(info.binding(SIGNER, OTHER).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 3);
    }

    #[tokio::test]
    async fn a_key_that_trades_another_account_is_a_mismatch_and_an_unknown_key_is_not() {
        // Another account's agent, or an account of its own: what it signs
        // lands somewhere other than the account that is read.
        for role in [agent_of(OTHER), json!({"role":"user"})] {
            assert_eq!(verdict(role).await, Binding::Mismatch);
        }
        // A key the exchange does not know is rejected by the exchange
        // itself, so the account is not refused for it.
        for role in [
            json!({"role":"missing"}),
            json!({"role":"vault"}),
            json!({"role":"subAccount","data":{"master":format!("{ACCOUNT:#x}")}}),
        ] {
            assert_eq!(verdict(role).await, Binding::NotAgent);
        }
        // That answer is remembered like a confirmation, so such an account
        // does not use up the lookups other accounts are waiting for.
        let (info, roles) = exchange().await;
        roles.says(SIGNER, json!({"role":"missing"}));
        for _ in 0..3 {
            assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::NotAgent);
        }
        assert_eq!(roles.asked(), 1);
        later(BINDING_TTL + Duration::from_secs(1)).await;
        roles.says(SIGNER, agent_of(ACCOUNT));
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 2);
    }

    #[tokio::test]
    async fn a_member_saving_a_key_gets_the_exchanges_answer_as_of_now() {
        let (info, roles) = exchange().await;
        // The key is not approved yet: remembered for the worker's sake...
        roles.says(SIGNER, json!({"role":"missing"}));
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::NotAgent);
        // ...but the member approves it and saves again a moment later.
        roles.says(SIGNER, agent_of(ACCOUNT));
        assert_eq!(info.binding_now(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 2);
        // What was learned is kept for everyone else.
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 2);
        // Past the allowance nothing is asked and nothing is claimed.
        assert_eq!(info.binding_now(SIGNER, ACCOUNT).await, Binding::Unknown);
        assert_eq!(roles.asked(), 2);
        // A key that is the account's own needs no question at any time.
        assert_eq!(info.binding_now(ACCOUNT, ACCOUNT).await, Binding::Confirmed);

        // A mismatch learned earlier stands when the exchange cannot be asked.
        let (info, roles) = exchange().await;
        roles.says(SIGNER, agent_of(OTHER));
        assert_eq!(info.binding_now(SIGNER, ACCOUNT).await, Binding::Mismatch);
        roles.failing.store(true, Ordering::Relaxed);
        assert_eq!(info.binding_now(SIGNER, ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), 2);
        assert_eq!(info.binding_now(SIGNER, ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), 2);
    }

    #[tokio::test]
    async fn an_answer_that_cannot_be_read_is_unknown_and_is_asked_for_again() {
        for role in [
            json!({"role":"superuser"}),
            json!({"role":"agent"}),
            json!({"role":"agent","data":{"user":"not an address"}}),
            json!({"role":"agent","data":{"master":format!("{ACCOUNT:#x}")}}),
            json!({"user":format!("{ACCOUNT:#x}")}),
            json!("agent"),
            Value::Null,
        ] {
            assert_eq!(verdict(role).await, Binding::Unknown);
        }
        // A request the exchange refuses is no answer either.
        let (info, roles) = exchange().await;
        roles.says(SIGNER, agent_of(ACCOUNT));
        roles.failing.store(true, Ordering::Relaxed);
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Unknown);
        // Nothing was kept: the next call asks again and gets the answer.
        roles.failing.store(false, Ordering::Relaxed);
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 2);
    }

    #[tokio::test]
    async fn a_mismatch_stands_until_the_exchange_gives_a_different_answer() {
        let (info, roles) = exchange().await;
        roles.says(SIGNER, agent_of(OTHER));
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Mismatch);
        // It is not asked about again within the minute...
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), 1);
        // ...and a lookup that then fails does not lift it.
        roles.failing.store(true, Ordering::Relaxed);
        later(MISMATCH_RECHECK + Duration::from_secs(1)).await;
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), 2);
        // Once the member has approved the key, the next answer restores it.
        roles.failing.store(false, Ordering::Relaxed);
        roles.says(SIGNER, agent_of(ACCOUNT));
        later(MISMATCH_RECHECK + Duration::from_secs(1)).await;
        assert_eq!(info.binding(SIGNER, ACCOUNT).await, Binding::Confirmed);
        assert_eq!(roles.asked(), 3);
    }

    #[tokio::test]
    async fn role_lookups_are_held_to_a_few_a_minute_whatever_the_number_of_accounts() {
        let (info, roles) = exchange().await;
        let signers: Vec<Address> = (1..=5).map(Address::repeat_byte).collect();
        // The second key acts for another account; the rest are approved.
        for signer in &signers {
            roles.says(*signer, agent_of(ACCOUNT));
        }
        roles.says(signers[1], agent_of(OTHER));
        let mut verdicts = Vec::new();
        for signer in &signers {
            verdicts.push(info.binding(*signer, ACCOUNT).await);
        }
        // Past the allowance nothing is sent, and nothing is concluded.
        assert_eq!(roles.asked(), ROLE_LOOKUPS_PER_MINUTE);
        let unknown = Binding::Unknown;
        let expected = [
            Binding::Confirmed,
            Binding::Mismatch,
            unknown,
            unknown,
            unknown,
        ];
        assert_eq!(verdicts, expected);
        // The known mismatch stands while the allowance is spent.
        assert_eq!(info.binding(signers[1], ACCOUNT).await, Binding::Mismatch);
        assert_eq!(roles.asked(), ROLE_LOOKUPS_PER_MINUTE);
        // A minute on, the allowance is back and the others take their turn.
        later(ROLE_LOOKUP_WINDOW + Duration::from_secs(1)).await;
        assert_eq!(info.binding(signers[0], ACCOUNT).await, Binding::Confirmed);
        assert_eq!(info.binding(signers[2], ACCOUNT).await, Binding::Confirmed);
        assert_eq!(info.binding(signers[3], ACCOUNT).await, Binding::Confirmed);
        assert_eq!(info.binding(signers[4], ACCOUNT).await, Binding::Unknown);
        assert_eq!(roles.asked(), 2 * ROLE_LOOKUPS_PER_MINUTE);
    }
}
