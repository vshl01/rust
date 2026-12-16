//! App settings, read from environment variables.

use std::env;

const DEFAULT_PORT: u16 = 8080;

pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub api_keys: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let port = match env::var("PORT") {
            Ok(value) => value
                .parse()
                .map_err(|_| format!("PORT must be a number from 0 to 65535, got {value:?}"))?,
            Err(env::VarError::NotPresent) => DEFAULT_PORT,
            Err(err) => return Err(format!("PORT is not readable: {err}")),
        };
        let database_url =
            env::var("DATABASE_URL").map_err(|_| "DATABASE_URL IS MISSING".to_string())?;

        let api_keys: Vec<String> = env::var("API_KEYS")
            .unwrap_or_default()
            .split(',')
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
            .collect();
        if api_keys.is_empty() {
            return Err("API_KEYS is missing".to_string());
        }

        Ok(Self {
            port,
            database_url,
            api_keys,
        })
    }
}
