use crate::{config, error::Result};
use log::trace;
use sqlx::{pool::PoolConnection, postgres::PgPoolOptions, PgConnection, Pool, Postgres, Transaction};

pub struct PointercratePool {
    connection_pool: Pool<Postgres>,
}

impl PointercratePool {
    pub fn clone_inner(&self) -> Pool<Postgres> {
        self.connection_pool.clone()
    }

    /// Grants the user with the given name every permission bit (administrator, moderator and
    /// all list permissions). Returns the number of users that were updated (0 if no user with
    /// that name exists).
    ///
    /// This exists to bootstrap the first administrator of a freshly deployed website without
    /// needing database shell access.
    pub async fn grant_all_permissions(&self, username: &str) -> std::result::Result<u64, sqlx::Error> {
        let result = sqlx::query("UPDATE members SET permissions = B'0110000000001110'::BIT(16) WHERE lower(name) = lower($1)")
            .bind(username)
            .execute(&self.connection_pool)
            .await?;

        Ok(result.rows_affected())
    }

    pub async fn init() -> Self {
        let pool = PointercratePool {
            connection_pool: PgPoolOptions::default()
                .max_connections(20)
                .connect(&config::database_url())
                .await
                .expect("Failed to connect to pointercrate database"),
        };

        pool.run_migrations().await;

        pool
    }

    /// Connects to the same database as [`PointercratePool::init`], but every connection of the returned pool
    /// has its `search_path` set to the `layout` schema first and the public schema second.
    ///
    /// That gives the Layout+ list its own copy of every demonlist table (demons, players, records, scores, ...),
    /// while the user accounts (the `members` table) are shared with the main list, since they are only found in
    /// the public schema.
    pub async fn init_layout() -> Self {
        let bootstrap = PgPoolOptions::default()
            .max_connections(1)
            .connect(&config::database_url())
            .await
            .expect("Failed to connect to pointercrate database");

        sqlx::query("CREATE SCHEMA IF NOT EXISTS layout")
            .execute(&bootstrap)
            .await
            .expect("Failed to create the Layout+ schema");

        bootstrap.close().await;

        let pool = PointercratePool {
            connection_pool: PgPoolOptions::default()
                .max_connections(10)
                .after_connect(|connection, _metadata| {
                    Box::pin(async move {
                        sqlx::query("SET search_path TO layout, public").execute(&mut *connection).await?;

                        Ok(())
                    })
                })
                .connect(&config::database_url())
                .await
                .expect("Failed to connect to pointercrate database"),
        };

        pool.run_layout_migrations().await;

        pool
    }

    /// Applies the regular migrations to the `layout` schema.
    ///
    /// sqlx's own migration runner cannot be used for this, because some of the migrations are not schema
    /// agnostic (e.g. a plain `CREATE EXTENSION`, or a hardcoded `public.record_status`), so the migration SQL is
    /// adjusted slightly before running it. Progress is tracked in `layout.applied_migrations`.
    async fn run_layout_migrations(&self) {
        let mut connection = self.connection_pool.acquire().await.expect("Failed to acquire a connection");

        sqlx::query("CREATE TABLE IF NOT EXISTS layout.applied_migrations (version BIGINT PRIMARY KEY)")
            .execute(&mut *connection)
            .await
            .expect("Failed to create the Layout+ migration table");

        let mut any_applied: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM layout.applied_migrations)")
            .fetch_one(&mut *connection)
            .await
            .expect("Failed to query applied Layout+ migrations");

        let migrator = sqlx::migrate!("../migrations");

        for migration in migrator.iter().filter(|migration| migration.migration_type.is_up_migration()) {
            let already_applied: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM layout.applied_migrations WHERE version = $1)")
                .bind(migration.version)
                .fetch_one(&mut *connection)
                .await
                .expect("Failed to query applied Layout+ migrations");

            if already_applied {
                continue;
            }

            // Later migrations may alter `members`, which only exists in the public schema after the cleanup below.
            // Give them a throwaway copy to alter, the cleanup below drops it again.
            if any_applied {
                sqlx::query("CREATE TABLE IF NOT EXISTS layout.members (LIKE public.members INCLUDING ALL)")
                    .execute(&mut *connection)
                    .await
                    .ok();
            }

            let sql = migration
                .sql
                .replace("CREATE EXTENSION CITEXT;", "CREATE EXTENSION IF NOT EXISTS CITEXT;")
                .replace("public.record_status", "record_status");

            let mut transaction = sqlx::Connection::begin(&mut *connection).await.expect("Failed to begin a transaction");

            sqlx::raw_sql(&sql)
                .execute(&mut *transaction)
                .await
                .unwrap_or_else(|err| panic!("Failed to apply Layout+ migration {}: {}", migration.version, err));

            sqlx::query("INSERT INTO layout.applied_migrations (version) VALUES ($1)")
                .bind(migration.version)
                .execute(&mut *transaction)
                .await
                .expect("Failed to record a Layout+ migration");

            transaction.commit().await.expect("Failed to commit a Layout+ migration");

            any_applied = true;
        }

        // User accounts are shared with the main list, so the (empty) copy of the members table in the layout
        // schema has to go, or it would shadow the real one. This explicitly only ever touches the `layout` schema.
        sqlx::query("DROP TABLE IF EXISTS layout.members CASCADE")
            .execute(&mut *connection)
            .await
            .expect("Failed to remove the Layout+ members table");
    }

    async fn run_migrations(&self) {
        let row = sqlx::query!(
            r#"
SELECT EXISTS (
    SELECT FROM pg_tables
    WHERE schemaname = 'public'
      AND tablename  = '__diesel_schema_migrations'
    )
AND NOT EXISTS (
    SELECT FROM pg_tables
    WHERE schemaname = 'public'
      AND tablename = '_sqlx_migrations'
) AS "unsupported_db_config!"
        "#,
        )
        .fetch_one(&self.connection_pool)
        .await
        .unwrap();

        if row.unsupported_db_config {
            panic!("Database has not been switched from diesel migrations to sqlx migrations. Please run the final migration from https://github.com/stadust/pointercrate-migration to switch")
        }

        sqlx::migrate!("../migrations")
            .run(&self.connection_pool)
            .await
            .expect("Failed to run migrations");
    }

    /// Gets a connection from the connection pool
    pub async fn connection(&self) -> Result<PoolConnection<Postgres>> {
        let mut connection = self.connection_pool.acquire().await?;

        audit_connection(&mut connection, 0).await?;

        Ok(connection)
    }

    pub async fn transaction(&self) -> Result<Transaction<'static, Postgres>> {
        let mut connection = self.connection_pool.begin().await?;

        audit_connection(&mut connection, 0).await?;

        Ok(connection)
    }
}

// Used for integration tests, when sqlx::test sets up a pool for us
impl From<Pool<Postgres>> for PointercratePool {
    fn from(connection_pool: Pool<Postgres>) -> Self {
        PointercratePool { connection_pool }
    }
}

pub async fn audit_connection(connection: &mut PgConnection, user_id: i32) -> Result<()> {
    trace!(
        "Creating connection of which usage will be attributed to user {} in audit logs",
        user_id
    );

    sqlx::query!("CREATE TEMPORARY TABLE IF NOT EXISTS active_user (id INTEGER)")
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM active_user").execute(&mut *connection).await?;
    sqlx::query!("INSERT INTO active_user (id) VALUES ($1)", user_id)
        .execute(connection)
        .await?;

    Ok(())
}
