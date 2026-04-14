use std::net;
use std::sync::Arc;

use axum::extract::Query;
use axum::response::IntoResponse;
use axum::extract::State;
use axum::Json;
use axum::http::StatusCode;
use axum::{
    routing::get, Router,
};
use tracing_subscriber;

mod ip_data_providers;

use ip_fetch::IpV4Data;
use ip_data_providers::db_ip as db_ip_provider;
use ip_data_providers::generic;

struct AppState {
    v4_data: IpV4Data,
    db_ip_v4_provider: generic::GenericProvider<db_ip_provider::ProviderDataType, net::Ipv4Addr>,
    db_ip_v6_provider: generic::GenericProvider<db_ip_provider::ProviderDataType, net::Ipv6Addr>,
}

#[tokio::main]
async fn main() {
    let port = 3000;

    let v4_data = IpV4Data::new("/home/kotashivateja/pd/ip-fetch/local_notes/GeoLite2-Country-CSV_20260410").unwrap();
    let (db_ip_v4_provider, db_ip_v6_provider) = db_ip_provider::new("/home/kotashivateja/pd/ip-fetch/local_notes/dbip-city-lite-2026-04.csv").unwrap();

    // initialize tracing
    tracing_subscriber::fmt::init();

    let state = Arc::new(AppState {
        v4_data,
        db_ip_v4_provider,
        db_ip_v6_provider,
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
    let data: Option<db_ip_provider::ProviderDataType>;

    match query_params.ip.parse::<net::IpAddr>() {
        Ok(net::IpAddr::V4(v4)) => {
            data = state.db_ip_v4_provider.get_data(v4);
        },
        Ok(net::IpAddr::V6(v6)) => {
            data = state.db_ip_v6_provider.get_data(v6);
        },
        Err(_) => {
            return (StatusCode::BAD_REQUEST, Json(Error { message: "bad input".into() })).into_response()
        }
    };

    // println!("{ip}");

    match data {
        Some(data) => {
            (StatusCode::OK, Json(data)).into_response()
        },
        None => {
            (StatusCode::NOT_FOUND, Json(Error { message: "data not found".into() })).into_response()
        }
    }
}
