use std::error::Error;

use rust_senior_be_assessment::{config::Config, db, http};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    let config = Config::from_env()?;
    let db = db::connect(&config.database_url).await?;
    let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;

    println!("listening on http://localhost:{}", config.port);
    axum::serve(listener, http::router(db, config.api_keys)).await?;

    Ok(())
}
