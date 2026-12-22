//! Races whose requests each use their own PostgreSQL connection.
//!
//! `refresh_database` runs a whole test on one connection, so nothing in such a test can block
//! on a row lock. A race test instead migrates a throwaway database, holds the contested row
//! until every contender is waiting for it, and then lets them all go.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use laravel::config::Env;
use laravel::db::{self, AssertSqlSafe};
use laravel::foundation::ApplicationBuilder;
use laravel::task;
use laravel::testing::prelude::*;

const DEADLINE: Duration = Duration::from_secs(20);

/// An application on a migrated database of its own, dropped with the application.
pub fn race_app() -> Application {
    static SEQUENCE: AtomicU32 = AtomicU32::new(0);

    let database = format!(
        "fresh_latch_race_{}_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed),
    );
    execute_as_admin(format!("CREATE DATABASE {database}"));
    let guard = DropDatabase(database.clone());

    on_own_runtime(|| async {
        let app = app_on(database.clone()).create();
        app.command("migrate --force").await.assert_successful();
    });

    app_on(database)
        .with_services(|services| {
            services.instance(guard);
        })
        .create()
}

/// Runs `contenders` while another transaction holds the row, and releases the row only once
/// `waiting` separate connections are blocked on a lock.
pub async fn contend<T>(
    table: &str,
    id: u64,
    waiting: usize,
    contenders: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    let locked = AtomicBool::new(false);
    let gate = db::transaction(async |_| {
        db::connection("postgres")?
            .query(AssertSqlSafe(format!(
                "SELECT id FROM {table} WHERE id = {id} FOR UPDATE"
            )))
            .statement()
            .await?;
        locked.store(true, Ordering::Release);

        let gate_pid = db::query!("SELECT pg_backend_pid()").scalar::<i32>().await?.unwrap();
        let started = Instant::now();
        loop {
            // pg_stat_activity is otherwise frozen for the length of a transaction...
            db::query!("SELECT pg_stat_clear_snapshot()").statement().await?;
            let blocked = db::query!(
                "SELECT COUNT(DISTINCT pid) FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock' AND pid <> {gate_pid}"
            )
            .scalar::<i64>()
            .await?
            .unwrap();

            if blocked == waiting as i64 {
                return Ok(());
            }
            assert!(
                started.elapsed() < DEADLINE,
                "expected {waiting} connections to wait on a lock, but saw {blocked}"
            );
            task::sleep(Duration::from_millis(10)).await;
        }
    });
    let contenders = async {
        while !locked.load(Ordering::Acquire) {
            task::sleep(Duration::from_millis(5)).await;
        }
        contenders.await
    };

    let ((), outcome) = tokio::try_join!(gate, contenders)?;

    Ok(outcome)
}

fn app_on(database: String) -> ApplicationBuilder {
    app::testing::configure_without_refresh()
        .with_env("DB_MAX_CONNECTIONS", "12")
        .with_config(move |config, env| {
            let url = env
                .get::<String>("DATABASE_URL")
                .expect("DATABASE_URL is set for tests");
            let (address, options) = url.split_at(url.find('?').unwrap_or(url.len()));
            let (server, _) = address.rsplit_once('/').expect("DATABASE_URL names a database");
            config.database.apply_env(&Env::from_iter([(
                "DATABASE_URL",
                format!("{server}/{database}{options}"),
            )]));
        })
}

/// Run SQL on the database the tests are configured with.
fn execute_as_admin(sql: String) {
    on_own_runtime(|| async {
        let app = app::testing::configure_without_refresh().create();
        app.scope(async || {
            db::connection("postgres")
                .expect("the tests run on PostgreSQL")
                .query(AssertSqlSafe(sql))
                .statement()
                .await
                .expect("the database user can create databases");
        })
        .await;
    });
}

/// Block on async work from the synchronous application factory and `Drop`, which both run
/// inside the test's runtime.
fn on_own_runtime<F: Future<Output = ()>>(work: impl FnOnce() -> F + Send) {
    std::thread::scope(|scope| {
        scope.spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("the test runtime can be created")
                .block_on(work());
        });
    });
}

struct DropDatabase(String);

impl Drop for DropDatabase {
    fn drop(&mut self) {
        execute_as_admin(format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.0));
    }
}
