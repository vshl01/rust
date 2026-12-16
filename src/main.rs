use std::error::Error;

use rust_senior_be_assessment::{config::Config, http};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;

    println!("listening on http://localhost:{}", config.port);
    axum::serve(listener, http::router()).await?;

    Ok(())
}
