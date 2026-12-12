//! The limiter of PostgreSQL mode: its counters live in `rate_counters`, so
//! every instance on the database counts against one allowance, and windows
//! follow the database's clock, so instances agree on them.

use std::time::Duration;

use sqlx::PgPool;
use sync_store::{BoxFut, Error, Limit, Limiter, Result, Taken};

/// Counters in the database, shared by every instance.
#[derive(Clone, Debug)]
pub struct PgLimiter {
    pool: PgPool,
}

fn db(error: sqlx::Error) -> Error {
    Error::internal(error)
}

fn int(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl PgLimiter {
    /// A limiter on `pool`'s database.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Deletes the counters of every window that has ended.
    /// [`Limiter::take`] also drops a key's ended windows when the key
    /// starts a new one.
    async fn prune_now(&self) -> Result<u64> {
        let done = sqlx::query!(
            "DELETE FROM rate_counters
             WHERE window_ends <= (SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint)"
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(done.rows_affected())
    }

    async fn used_now(&self, key: &[u8], limit: Limit) -> Result<u64> {
        let window = int(limit.window_ms());
        let row = sqlx::query!(
            "WITH clock AS (
                 SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint AS now
             )
             SELECT used FROM rate_counters, clock
             WHERE key = $1 AND window_ms = $2 AND window_ends = (clock.now / $2 + 1) * $2",
            key,
            window
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(row.map_or(0, |row| u64::try_from(row.used).unwrap_or(0)))
    }

    async fn take_now(&self, key: &[u8], cost: u64, limit: Limit) -> Result<Taken> {
        let window = int(limit.window_ms());
        let (cost_at, allowance) = (int(cost), int(limit.allowance));
        // One statement reads the database's clock, adds the cost only while
        // it fits, so instances that take from one key at once never pass the
        // allowance together, and on the key's first take in a window drops
        // its ended windows. The window's length is part of the row's key, as
        // in memory, so two limits on one key never share a count.
        let row = sqlx::query!(
            r#"WITH clock AS (
                   SELECT now, (now / $2::bigint + 1) * $2::bigint AS ends
                   FROM (SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint AS now) t
               ),
               taken AS (
                   INSERT INTO rate_counters (key, window_ms, window_ends, used)
                   SELECT $1, $2, clock.ends, $3::bigint FROM clock WHERE $3::bigint <= $4::bigint
                   ON CONFLICT (key, window_ms, window_ends)
                   DO UPDATE SET used = rate_counters.used + excluded.used
                   WHERE rate_counters.used + excluded.used <= $4::bigint
                   RETURNING used
               ),
               ended AS (
                   DELETE FROM rate_counters
                   WHERE key = $1 AND window_ends <= (SELECT now FROM clock)
                     AND EXISTS (SELECT 1 FROM taken WHERE used = $3::bigint)
               )
               SELECT clock.now AS "now!", clock.ends AS "ends!",
                      (SELECT used FROM taken) AS "used?"
               FROM clock"#,
            key,
            window,
            cost_at,
            allowance
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        if row.used.is_some() {
            return Ok(Taken::Allowed);
        }
        let (now, ends) = (u64::try_from(row.now), u64::try_from(row.ends));
        let (Ok(now), Ok(ends)) = (now, ends) else {
            return Err(Error::internal("the database's clock is before 1970"));
        };
        Ok(Taken::Refused {
            retry_after: Duration::from_millis(ends.saturating_sub(now)),
        })
    }
}

impl Limiter for PgLimiter {
    fn take<'a>(&'a self, key: &'a [u8], cost: u64, limit: Limit) -> BoxFut<'a, Result<Taken>> {
        Box::pin(self.take_now(key, cost, limit))
    }

    fn used<'a>(&'a self, key: &'a [u8], limit: Limit) -> BoxFut<'a, Result<u64>> {
        Box::pin(self.used_now(key, limit))
    }

    fn prune(&self) -> BoxFut<'_, Result<u64>> {
        Box::pin(self.prune_now())
    }
}
