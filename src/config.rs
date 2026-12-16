//! App settings, read from environment variables.

use std::env;

const DEFAULT_PORT: u16 = 8080;

pub struct Config {
    pub port: u16,
    pub database_url: String,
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

        Ok(Self { port, database_url })
    }
}
