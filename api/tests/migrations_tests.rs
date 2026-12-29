//! Migration tests: the auth schema applies cleanly and enforces the
//! constraints the auth design relies on (unique email, foreign keys).
//!
//! These exercise the schema directly through the entities; HTTP-level
//! behaviour gets its own feature tests (`auth_tests.rs`).

use sea_orm::{ActiveModelTrait, ActiveValue, ColumnTrait, Database, EntityTrait, QueryFilter};
use tabby_api::entity::{api_token, session, user};
use tabby_api_migration::{Migrator, MigratorTrait};

/// In-memory SQLite with a single pooled connection: every query shares
/// one connection, so the migrated schema is consistent across them.
async fn migrated_db() -> sea_orm::DatabaseConnection {
    let mut options = sea_orm::ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.expect("connect");
    Migrator::up(&db, None).await.expect("apply migrations");
    db
}

fn now() -> sea_orm::entity::prelude::TimeDateTimeWithTimeZone {
    sea_orm::entity::prelude::TimeDateTimeWithTimeZone::now_utc()
}

#[tokio::test]
async fn migrations_apply_and_round_trip_a_user() {
    let db = migrated_db().await;

    let created = user::ActiveModel {
        email: ActiveValue::Set("user@example.com".to_owned()),
        password_hash: ActiveValue::Set("$argon2id$v=19$dummy".to_owned()),
        created_at: ActiveValue::Set(now()),
        updated_at: ActiveValue::Set(now()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect("insert user");

    assert!(created.id > 0, "auto-increment id assigned");

    let found = user::Entity::find()
        .filter(user::Column::Email.eq("user@example.com"))
        .one(&db)
        .await
        .expect("query")
        .expect("user exists");
    assert_eq!(found.id, created.id);
    assert_eq!(found.email, "user@example.com");
}

#[tokio::test]
async fn migrating_twice_is_a_no_op() {
    let db = migrated_db().await;
    Migrator::up(&db, None)
        .await
        .expect("second migrate is tracked");
}

#[tokio::test]
async fn duplicate_email_is_rejected() {
    let db = migrated_db().await;

    insert_user(&db, "user@example.com")
        .await
        .expect("first user");
    let error = insert_user(&db, "user@example.com")
        .await
        .expect_err("unique email");
    assert!(
        matches!(error, sea_orm::DbErr::Query(_)),
        "expected a database constraint error, got {error:?}"
    );
}

async fn insert_user(
    db: &sea_orm::DatabaseConnection,
    email: &str,
) -> Result<user::Model, sea_orm::DbErr> {
    user::ActiveModel {
        email: ActiveValue::Set(email.to_owned()),
        password_hash: ActiveValue::Set("x".to_owned()),
        created_at: ActiveValue::Set(now()),
        updated_at: ActiveValue::Set(now()),
        ..Default::default()
    }
    .insert(db)
    .await
}

#[tokio::test]
async fn foreign_keys_are_enforced() {
    let db = migrated_db().await;

    // SQLx enables `PRAGMA foreign_keys` for SQLite by default, so the
    // same FK behaviour holds on both backends.
    let error = api_token::ActiveModel {
        user_id: ActiveValue::Set(999),
        token_hash: ActiveValue::Set("hash".to_owned()),
        display_hint: ActiveValue::Set("tbl_…abcd".to_owned()),
        name: ActiveValue::Set("orphan".to_owned()),
        created_at: ActiveValue::Set(now()),
        updated_at: ActiveValue::Set(now()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect_err("FK violation");
    assert!(
        matches!(error, sea_orm::DbErr::Query(_)),
        "expected a database constraint error, got {error:?}"
    );
}

#[tokio::test]
async fn session_round_trips_by_hashed_id() {
    let db = migrated_db().await;

    let user_row = user::ActiveModel {
        email: ActiveValue::Set("session-user@example.com".to_owned()),
        password_hash: ActiveValue::Set("x".to_owned()),
        created_at: ActiveValue::Set(now()),
        updated_at: ActiveValue::Set(now()),
        ..Default::default()
    }
    .insert(&db)
    .await
    .expect("insert user");

    session::ActiveModel {
        id_hash: ActiveValue::Set("a".repeat(64)),
        user_id: ActiveValue::Set(user_row.id),
        data: ActiveValue::Set(r#"{"user_id":1}"#.to_owned()),
        expiry_date: ActiveValue::Set(now()),
    }
    .insert(&db)
    .await
    .expect("insert session");

    let found = session::Entity::find_by_id("a".repeat(64))
        .one(&db)
        .await
        .expect("query")
        .expect("session exists");
    assert_eq!(found.user_id, user_row.id);
}
