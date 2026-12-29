//! SeaORM-backed [`tower_sessions::session_store::SessionStore`].
//!
//! Session rows are keyed by the SHA-256 (hex) of the session ID, never
//! the raw ID: a leaked table or key dump cannot be replayed as cookies
//! (the pattern Loco's session stores use). The session data map is
//! stored as JSON. This keeps "one ORM, one migration story" — the session
//! table lives in `tabby-api-migration` like every other table.

use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter};
use sha2::{Digest, Sha256};
use tower_sessions::session::{Id, Record};
use tower_sessions::session_store::{Error as StoreError, ExpiredDeletion, SessionStore};

use crate::entity::session;

#[derive(Clone, Debug)]
pub struct SeaOrmSessionStore {
    db: DatabaseConnection,
}

impl SeaOrmSessionStore {
    #[must_use]
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    /// SHA-256 (hex) of the session ID — the storage key. The ID itself
    /// is a 128-bit CSPRNG value (tower-sessions generates it with `rand`),
    /// which meets the OWASP ≥128-bit minimum for session identifiers.
    fn id_hash(session_id: &Id) -> String {
        use std::fmt::Write as _;

        let digest = Sha256::digest(session_id.0.to_be_bytes());
        let mut hex = String::with_capacity(digest.len() * 2);
        for byte in digest {
            // Writing to a `String` via `fmt::Write` cannot fail.
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    }
}

#[async_trait::async_trait]
impl SessionStore for SeaOrmSessionStore {
    /// Upsert keyed on the hashed ID, in one statement per backend.
    ///
    /// `save` is called for modifications of existing sessions — and the
    /// middleware can call it more than once per session (explicit saves
    /// plus `with_always_save`), so a plain INSERT would violate the PK on
    /// the second call. SQLite and PostgreSQL both support an on-conflict
    /// update; the two statements below are the portable form.
    ///
    /// The middleware only saves non-empty sessions, and in v1 the only
    /// writer of non-empty sessions is login (which always sets the
    /// `user_id` key), so the FK column is always populated; a missing
    /// key is treated as a backend error rather than silently storing 0.
    async fn save(&self, record: &Record) -> tower_sessions::session_store::Result<()> {
        let id_hash = Self::id_hash(&record.id);
        let data = serde_json::to_string(&record.data)
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        let user_id = record
            .data
            .get(crate::features::auth::service::SESSION_USER_ID_KEY)
            .and_then(serde_json::Value::as_i64)
            .ok_or_else(|| StoreError::Backend("session data missing user_id".to_owned()))?;

        let values = vec![
            sea_orm::Value::from(id_hash),
            sea_orm::Value::from(user_id),
            sea_orm::Value::from(data),
            sea_orm::Value::from(record.expiry_date),
        ];

        let statement = match self.db.get_database_backend() {
            sea_orm::DbBackend::Sqlite => sea_orm::Statement::from_sql_and_values(
                sea_orm::DbBackend::Sqlite,
                "INSERT OR REPLACE INTO session (id_hash, user_id, data, expiry_date) \
                 VALUES (?, ?, ?, ?)",
                values,
            ),
            sea_orm::DbBackend::Postgres => sea_orm::Statement::from_sql_and_values(
                sea_orm::DbBackend::Postgres,
                "INSERT INTO session (id_hash, user_id, data, expiry_date) \
                 VALUES ($1, $2, $3, $4) \
                 ON CONFLICT (id_hash) DO UPDATE SET \
                 user_id = $2, data = $3, expiry_date = $4",
                values,
            ),
            backend => {
                return Err(StoreError::Backend(format!(
                    "unsupported database backend: {backend:?}"
                )));
            }
        };

        self.db
            .execute_raw(statement)
            .await
            .map_err(|error| StoreError::Backend(error.to_string()))?;

        Ok(())
    }

    /// Load by hashed ID, filtering expired rows (expired sessions are
    /// `None`, matching the memory store's `is_active` filter).
    async fn load(&self, session_id: &Id) -> tower_sessions::session_store::Result<Option<Record>> {
        let id_hash = Self::id_hash(session_id);
        let now = time::OffsetDateTime::now_utc();

        let model = session::Entity::find()
            .filter(session::Column::IdHash.eq(id_hash))
            .filter(session::Column::ExpiryDate.gt(now))
            .one(&self.db)
            .await
            .map_err(|error| StoreError::Backend(error.to_string()))?;

        let Some(model) = model else {
            return Ok(None);
        };

        let data: std::collections::HashMap<String, serde_json::Value> =
            serde_json::from_str(&model.data)
                .map_err(|error| StoreError::Backend(error.to_string()))?;

        Ok(Some(Record {
            // The identity lives in the cookie, not the row: rebuild the
            // record around the ID the caller presented.
            id: *session_id,
            data,
            expiry_date: model.expiry_date,
        }))
    }

    async fn delete(&self, session_id: &Id) -> tower_sessions::session_store::Result<()> {
        let id_hash = Self::id_hash(session_id);
        session::Entity::delete_by_id(id_hash)
            .exec(&self.db)
            .await
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        Ok(())
    }

    /// 128-bit random IDs make collisions a non-issue; the default
    /// implementation (which delegates to `save` and logs a warning) is
    /// replaced here to keep the hot path quiet.
    async fn create(&self, record: &mut Record) -> tower_sessions::session_store::Result<()> {
        self.save(record).await
    }
}

#[async_trait::async_trait]
impl ExpiredDeletion for SeaOrmSessionStore {
    /// Delete expired rows in batches of one statement; driven by a
    /// periodic task spawned in `main.rs` (the `expiry_date` index makes
    /// the scan cheap).
    async fn delete_expired(&self) -> tower_sessions::session_store::Result<()> {
        let now = time::OffsetDateTime::now_utc();
        session::Entity::delete_many()
            .filter(session::Column::ExpiryDate.lte(now))
            .exec(&self.db)
            .await
            .map_err(|error| StoreError::Backend(error.to_string()))?;
        Ok(())
    }
}
