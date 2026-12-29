//! Entity definitions for the auth schema.
//!
//! Entities mirror the tables created by `tabby-api-migration`. Timestamp
//! columns use the `time`-crate alias (`TimeDateTimeWithTimeZone`) so they
//! line up with the `time` types used by the session stack.

pub mod api_token;
pub mod session;
pub mod user;
