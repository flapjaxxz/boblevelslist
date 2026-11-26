use pointercrate_core::util::from_env_or_default;
use sqlx::{PgConnection, Row};
use std::sync::atomic::{AtomicI16, Ordering};

// Values saved by list administrators (User Area -> Demons). 0 means "not set", in which case the
// LIST_SIZE / EXTENDED_LIST_SIZE environment variables (or their defaults) are used.
static LIST_SIZE_SETTING: AtomicI16 = AtomicI16::new(0);
static EXTENDED_LIST_SIZE_SETTING: AtomicI16 = AtomicI16::new(0);

pub fn list_size() -> i16 {
    match LIST_SIZE_SETTING.load(Ordering::Relaxed) {
        0 => from_env_or_default("LIST_SIZE", 50),
        size => size,
    }
}

pub fn extended_list_size() -> i16 {
    match EXTENDED_LIST_SIZE_SETTING.load(Ordering::Relaxed) {
        0 => from_env_or_default("EXTENDED_LIST_SIZE", 100),
        size => size,
    }
}

/// Whether the given main list / extended list sizes are acceptable
pub fn are_valid_brackets(list_size: i16, extended_list_size: i16) -> bool {
    list_size >= 1 && extended_list_size > list_size
}

/// Loads the brackets saved in the database (if any) into memory. Call once at startup.
pub async fn load_from_database(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    let rows = sqlx::query("SELECT key, value FROM list_settings WHERE key IN ('list_size', 'extended_list_size')")
        .fetch_all(connection)
        .await?;

    for row in rows {
        let key: String = row.try_get("key")?;
        let value: i32 = row.try_get("value")?;

        match key.as_str() {
            "list_size" => LIST_SIZE_SETTING.store(value as i16, Ordering::Relaxed),
            "extended_list_size" => EXTENDED_LIST_SIZE_SETTING.store(value as i16, Ordering::Relaxed),
            _ => {},
        }
    }

    Ok(())
}

/// Persists the brackets. Call [`apply_brackets`] once the transaction has been committed.
pub async fn save_brackets(list_size: i16, extended_list_size: i16, connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    for (key, value) in [("list_size", list_size), ("extended_list_size", extended_list_size)] {
        sqlx::query("INSERT INTO list_settings (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value")
            .bind(key)
            .bind(value as i32)
            .execute(&mut *connection)
            .await?;
    }

    Ok(())
}

pub fn apply_brackets(list_size: i16, extended_list_size: i16) {
    LIST_SIZE_SETTING.store(list_size, Ordering::Relaxed);
    EXTENDED_LIST_SIZE_SETTING.store(extended_list_size, Ordering::Relaxed);
}
