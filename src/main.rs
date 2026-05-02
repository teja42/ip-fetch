use std::net;
use std::sync::Arc;

use axum::Json;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Router, routing::get};
use tracing_subscriber;

mod ip_data_providers;
use ip_data_providers::rir;

struct AppState {
    rir_ip_v4_provider: rir::Ipv4Provider,
    rir_ip_v6_provider: rir::Ipv6Provider,
}

#[tokio::main]
async fn main() {
    let port = match std::env::var("IP_FETCH_PORT") {
        Ok(port) => port,
        Err(_) => "3000".to_owned(),
    };

    // initialize tracing
    tracing_subscriber::fmt::init();

    let current_dir = std::env::current_dir().expect("Failed to get current directory");
    let current_dir = current_dir.as_path();

    let rir_sources = [
        current_dir
            .join("./local_notes/rir/delegated-afrinic-extended-latest")
            .to_str()
            .unwrap()
            .to_owned(),
        current_dir
            .join("./local_notes/rir/delegated-apnic-extended-latest")
            .to_str()
            .unwrap()
            .to_owned(),
        current_dir
            .join("./local_notes/rir/delegated-arin-extended-latest")
            .to_str()
            .unwrap()
            .to_owned(),
        current_dir
            .join("./local_notes/rir/delegated-lacnic-extended-latest")
            .to_str()
            .unwrap()
            .to_owned(),
        current_dir
            .join("./local_notes/rir/delegated-ripencc-extended-latest")
            .to_str()
            .unwrap()
            .to_owned(),
    ];
    let (rir_ip_v4_provider, rir_ip_v6_provider) = rir::new(&rir_sources[..]).unwrap();

    let state = Arc::new(AppState {
        rir_ip_v4_provider,
        rir_ip_v6_provider,
    });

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

async fn root() -> &'static str {
    "Hello, World!"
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

    match query_params.ip.parse::<net::IpAddr>() {
        Ok(net::IpAddr::V4(v4)) => {
            data = state.rir_ip_v4_provider.get_data(v4);
        }
        Ok(net::IpAddr::V6(v6)) => {
            data = state.rir_ip_v6_provider.get_data(v6);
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

    // println!("{ip}");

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
