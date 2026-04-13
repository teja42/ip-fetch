use axum::extract::Query;
use axum::response::IntoResponse;
use axum::extract::State;
use std::sync::Arc;
use axum::Json;
use axum::http::StatusCode;
use axum::{
    routing::get, Router,
};
use tracing_subscriber;
use ip_fetch::IpV4Data;
use std::net;

struct AppState {
    v4_data: IpV4Data,
}

#[tokio::main]
async fn main() {
    let port = 3000;

    let v4_data = IpV4Data::new("/home/kotashivateja/pd/ip-fetch/local_notes/GeoLite2-Country-CSV_20260410").unwrap();

    // initialize tracing
    tracing_subscriber::fmt::init();

    let state = Arc::new(AppState {
        v4_data,
    });

    let app = Router::new()
        .route("/", get(root))
        .route("/ip", get(get_ip_data))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap();

    println!("{}", format!("server online on port {port}"));

    axum::serve(listener, app).await.unwrap();
}

async fn root() -> &'static str {
    "Hello, World!"
}

#[derive(serde::Deserialize)]
struct IpDataQueryParams {
    ip: String,
}

#[derive(serde::Serialize)]
struct Error { message: String }

async fn get_ip_data(
    State(state): State<Arc<AppState>>,
    Query(query_params): Query<IpDataQueryParams>
) -> impl IntoResponse {
    let ip: net::Ipv4Addr = match query_params.ip.parse() {
        Ok(res) => res,
        Err(_) => {
            return (StatusCode::BAD_REQUEST, Json(Error { message: "bad input".into() })).into_response()
        }
    };

    println!("{ip}");

    match state.v4_data.get_data_for_ipv4(ip) {
        Some(data) => {
            (StatusCode::OK, Json(data)).into_response()
        },
        None => {
            (StatusCode::NOT_FOUND, Json(Error { message: "data not found".into() })).into_response()
        }
    }
}
