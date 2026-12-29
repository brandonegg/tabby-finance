use std::env::VarError;
use std::fmt;

/// Application configuration.
///
/// This is the only module that reads environment variables. Defaults are
/// `HOST=127.0.0.1`, `PORT=3000`, `RUST_LOG=info`, and
/// `DATABASE_URL=sqlite://tabby.db?mode=rwc`.
#[derive(Clone, Debug)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub rust_log: String,
    pub database_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 3000,
            rust_log: "info".to_owned(),
            database_url: "sqlite://tabby.db?mode=rwc".to_owned(),
        }
    }
}

impl Config {
    /// Read configuration from `HOST`, `PORT`, `RUST_LOG`, and
    /// `DATABASE_URL`, falling back to defaults for unset variables.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if a variable is not valid Unicode or if
    /// `PORT` is not a valid `u16`.
    pub fn from_env() -> Result<Self, ConfigError> {
        let mut config = Self::default();

        if let Some(host) = env_var("HOST")? {
            config.host = host;
        }
        if let Some(port) = env_var("PORT")? {
            config.port = port
                .parse()
                .map_err(|_| ConfigError::InvalidValue(format!("PORT={port:?}")))?;
        }
        if let Some(rust_log) = env_var("RUST_LOG")? {
            config.rust_log = rust_log;
        }
        if let Some(database_url) = env_var("DATABASE_URL")? {
            config.database_url = database_url;
        }

        Ok(config)
    }
}

fn env_var(name: &str) -> Result<Option<String>, ConfigError> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(ConfigError::InvalidValue(name.to_string())),
    }
}

#[derive(Debug)]
pub enum ConfigError {
    InvalidValue(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue(value) => write!(f, "invalid configuration value: {value}"),
        }
    }
}

impl std::error::Error for ConfigError {}
