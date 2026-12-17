//! How the API process starts and stops.
//! It never logs request bodies, wallet keys, headers, upstream errors or scores.
//!
//! The trading worker, which is deployed separately and lives in this module
//! in the private source, is WITHHELD FROM THE PUBLIC SOURCE (see
//! [`crate::withheld`]).
use crate::{
    api::AppState,
    exchange::Info,
    security::{Auth, backend_url, http_client},
    state::RedisStore,
    strategy::Scorers,
};
use anyhow::{Context, Result, ensure};
use secrecy::{ExposeSecret, SecretString};
use std::{future::Future, sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;
pub fn secret(key: &str) -> Result<SecretString> {
    let v = std::env::var(key).map_err(|_| anyhow::anyhow!("required secret missing"))?;
    ensure!(v.len() >= 32, "required secret too short");
    Ok(v.into())
}
fn flag(key: &str) -> bool {
    std::env::var(key).as_deref() == Ok("true")
}
/// Cancels `cancel` on Ctrl-C and, on Unix, on SIGTERM, which is what a
/// container platform sends to stop a deployment. The handler is installed
/// before this returns, so a signal can never arrive ahead of it, and a failure
/// to install it stops the start instead of leaving the process without one.
fn shutdown(cancel: CancellationToken) -> std::io::Result<impl Future<Output = ()>> {
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    Ok(async move {
        #[cfg(unix)]
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=terminate.recv()=>{}}
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
        cancel.cancel();
    })
}
pub async fn serve() -> Result<()> {
    crate::platform::hosting::log_panics_by_place();
    let auth = Arc::new(Auth::new(
        secret("BOT_INTERNAL_SECRET")?,
        secret("JWT_SECRET")?,
    )?);
    let store = Arc::new(
        RedisStore::connect(
            &std::env::var("REDIS_URL")
                .context("REDIS_URL required")?
                .into(),
        )
        .await?,
    );
    let db = crate::platform::Database::connect(
        &std::env::var("DATABASE_URL").context("DATABASE_URL required")?,
    )
    .await?;
    db.verify_schema().await?;
    db.init_audio_briefings().await?;
    let vault = Arc::new(crate::vault::Vault::new(secret("ENCRYPTION_KEY")?)?);
    let (mut ephemeris_child, ephemeris_url) = start_ephemeris().await?;
    let state = crate::platform::Platform {
        core: AppState {
            auth,
            store,
            scorers: Arc::new(Scorers::new()?),
            info: Info::new(
                flag("HL_TESTNET"),
                std::env::var("HL_ASSET_DEX_MAP").ok().as_deref(),
            )?,
            cpu: Arc::new(tokio::sync::Semaphore::new(2)),
        },
        db,
        vault,
        http: http_client()?,
    };
    crate::platform::hosting::readiness(&state).await?;
    // Before a request is served: the marks and a stop Redis holds are
    // recorded in the database, and a stop the database holds is put back
    // into Redis. The worker has no database and cannot do this.
    state.restore_durable_state().await;
    let ready = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let cancel = CancellationToken::new();
    tokio::spawn(shutdown(cancel.clone())?);
    let probe_state = state.clone();
    let probe_ready = ready.clone();
    let probe_cancel = cancel.clone();
    let probe = tokio::spawn(async move {
        loop {
            tokio::select! { _=probe_cancel.cancelled()=>break, _=tokio::time::sleep(Duration::from_secs(10))=>{} }
            let ok = tokio::time::timeout(
                Duration::from_secs(15),
                crate::platform::hosting::readiness(&probe_state),
            )
            .await
            .is_ok_and(|r| r.is_ok());
            probe_ready.store(ok, std::sync::atomic::Ordering::Release);
        }
    });
    // The closes of the listed shares are fetched before a page asks for them.
    let warmed = state.core.info.clone();
    let warm_cancel = cancel.clone();
    let warming = tokio::spawn(async move {
        loop {
            warmed.warm(chrono::Utc::now().timestamp_millis()).await;
            tokio::select! { _=warm_cancel.cancelled()=>break, _=tokio::time::sleep(WARM_EVERY)=>{} }
        }
    });
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "8090".into())
        .parse::<u16>()
        .context("invalid API port")?;
    let bind = std::env::var("RUST_API_BIND").unwrap_or_else(|_| format!("[::]:{port}"));
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .context("API listener unavailable")?;
    let dist = std::env::var("FRONTEND_DIST").unwrap_or_else(|_| "dist".into());
    let app = crate::platform::hosting::router(
        crate::platform::hosting::Hosting {
            platform: state,
            ready: ready.clone(),
            started_at: chrono::Utc::now().to_rfc3339(),
            ephemeris_url,
        },
        dist.into(),
    )?;
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(cancel.clone().cancelled_owned());
    let server = std::future::IntoFuture::into_future(server);
    tokio::pin!(server);
    let result = tokio::select! {
        r=&mut server => r.map_err(anyhow::Error::from),
        _=async { if let Some(child)=ephemeris_child.as_mut() {let _=child.wait().await;} else {std::future::pending::<()>().await;} } => Err(anyhow::anyhow!("local ephemeris process stopped")),
    };
    ready.store(false, std::sync::atomic::Ordering::Release);
    cancel.cancel();
    warming.abort();
    let _ = probe.await;
    if let Some(child) = ephemeris_child.as_mut() {
        let _ = child.kill().await;
    }
    result
}
/// How often the listed shares' closes are looked after. A day's closes are
/// asked for once, and again only while one is missing.
const WARM_EVERY: Duration = Duration::from_secs(600);
async fn start_ephemeris() -> Result<(Option<tokio::process::Child>, reqwest::Url)> {
    if let Ok(binary) = std::env::var("EPHEMERIS_BINARY") {
        let port = std::env::var("EPHEMERIS_LOCAL_PORT")
            .unwrap_or_else(|_| "8091".into())
            .parse::<u16>()?;
        let url = format!("http://127.0.0.1:{port}");
        let secret = SecretString::from(format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ));
        let data =
            std::env::var("ASTRADIA_EPHEMERIS_PATH").context("ephemeris data path required")?;
        let mut child = tokio::process::Command::new(binary)
            .env_clear()
            .env("EPHEMERIS_SERVICE_SECRET", secret.expose_secret())
            .env("EPHEMERIS_BIND", format!("127.0.0.1:{port}"))
            .env("ASTRADIA_EPHEMERIS_PATH", data)
            .kill_on_drop(true)
            .spawn()
            .context("ephemeris failed to start")?;
        let configure_url = url.clone();
        tokio::task::spawn_blocking(move || crate::ephemeris::configure(configure_url, secret))
            .await??;
        let mut started = false;
        for _ in 0..50 {
            ensure!(
                child.try_wait()?.is_none(),
                "ephemeris stopped during startup"
            );
            if tokio::task::spawn_blocking(|| crate::ephemeris::sky(chrono::Utc::now()))
                .await?
                .is_ok()
            {
                started = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        ensure!(started, "ephemeris not ready");
        Ok((Some(child), reqwest::Url::parse(&url)?))
    } else {
        // Development/test bridge only. Production ships the public Swiss
        // executable in this existing service, with no extra Railway service.
        ensure!(
            std::env::var("RAILWAY_ENVIRONMENT_ID").is_err(),
            "production requires local ephemeris"
        );
        tokio::task::spawn_blocking(crate::ephemeris::init).await??;
        Ok((
            None,
            backend_url(
                &std::env::var("EPHEMERIS_SERVICE_URL")?,
                flag("EPHEMERIS_ALLOW_LOOPBACK"),
            )?,
        ))
    }
}
