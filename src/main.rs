use axum::{
    routing::get, Router,
};
use tracing_subscriber;

#[tokio::main]
async fn main() {
    let port = 3000;

    // initialize tracing
    tracing_subscriber::fmt::init();

    let app = Router::new()
        .route("/", get(root));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap();

    println!("{}", format!("server online on port {port}"));

    axum::serve(listener, app).await.unwrap();
}

async fn root() -> &'static str {
    "Hello, World!"
}
