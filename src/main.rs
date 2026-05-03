use std::net;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Router, routing::get};
use arc_swap::ArcSwap;
use tracing_subscriber;

mod downloader;
mod ip_data_providers;
use downloader::RirProviders;
use ip_data_providers::rir;

pub struct AppState {
    providers: ArcSwap<RirProviders>,
}

#[tokio::main]
async fn main() {
    let port = std::env::var("IP_FETCH_PORT").unwrap_or_else(|_| "3000".to_owned());
    let data_dir = std::env::var("IP_FETCH_DATA_DIR").unwrap_or_else(|_| "./data/rir".to_owned());
    let refresh_secs: u64 = std::env::var("IP_FETCH_REFRESH_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(86400);

    // initialize tracing
    tracing_subscriber::fmt::init();

    let data_dir = PathBuf::from(data_dir);

    // Serve from any data already on disk so the endpoint is up immediately;
    // the background task will fetch fresh files and swap them in.
    let initial = downloader::load_from_disk(&data_dir)
        .map(Arc::new)
        .unwrap_or_else(|e| {
            tracing::warn!("no usable RIR data on disk ({e}); serving empty until first refresh");
            Arc::new(build_empty_providers())
        });

    let state = Arc::new(AppState {
        providers: ArcSwap::from(initial),
    });

    tokio::spawn(downloader::refresh_task(
        data_dir,
        state.clone(),
        Duration::from_secs(refresh_secs),
    ));

    let app = Router::new()
        .route("/", get(root))
        .route("/ip", get(get_ip_data))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .unwrap();

    println!("{}", format!("server online on port {port}"));

    axum::serve(listener, app).await.unwrap();
}

fn build_empty_providers() -> RirProviders {
    RirProviders {
        v4: rir::Ipv4Provider::new(Vec::new()),
        v6: rir::Ipv6Provider::new(Vec::new()),
    }
}

async fn root() -> &'static str {
    "Hello!\n\nThis is a free IP to country resolution API. Data is obtained from RIRs (Regional Internet Registry) and refreshed daily.\nSupports Ipv4 and Ipv6.\n\nUsage:\nGET https://ipfetch.net/ip?ip=1.1.1.1\n\nexample:\ncurl https://ipfetch.net/ip?ip=8.8.8.8\ncurl https://ipfetch.net/ip?ip=2001:de2:0:1::10"
}

#[derive(serde::Deserialize)]
struct IpDataQueryParams {
    ip: String,
}

#[derive(serde::Serialize)]
struct Error {
    message: String,
}

async fn get_ip_data(
    State(state): State<Arc<AppState>>,
    Query(query_params): Query<IpDataQueryParams>,
) -> impl IntoResponse {
    let data: Option<rir::ProviderData>;

    let providers = state.providers.load_full();

    match query_params.ip.parse::<net::IpAddr>() {
        Ok(net::IpAddr::V4(v4)) => {
            data = providers.v4.get_data(v4);
        }
        Ok(net::IpAddr::V6(v6)) => {
            data = providers.v6.get_data(v6);
        }
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(Error {
                    message: "bad input".into(),
                }),
            )
                .into_response();
        }
    };

    match data {
        Some(data) => (StatusCode::OK, Json(data)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(Error {
                message: "data not found".into(),
            }),
        )
            .into_response(),
    }
}
