use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::ip_data_providers::rir;

pub struct RirProviders {
    pub v4: rir::Ipv4Provider,
    pub v6: rir::Ipv6Provider,
}

const RIR_SOURCES: &[(&str, &str)] = &[
    (
        "https://ftp.afrinic.net/pub/stats/afrinic/delegated-afrinic-extended-latest",
        "delegated-afrinic-extended-latest",
    ),
    (
        "https://ftp.apnic.net/stats/apnic/delegated-apnic-extended-latest",
        "delegated-apnic-extended-latest",
    ),
    (
        "https://ftp.arin.net/pub/stats/arin/delegated-arin-extended-latest",
        "delegated-arin-extended-latest",
    ),
    (
        "https://ftp.lacnic.net/pub/stats/lacnic/delegated-lacnic-extended-latest",
        "delegated-lacnic-extended-latest",
    ),
    (
        "https://ftp.ripe.net/pub/stats/ripencc/delegated-ripencc-extended-latest",
        "delegated-ripencc-extended-latest",
    ),
];

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub fn load_from_disk(data_dir: &Path) -> Result<RirProviders, BoxError> {
    let mut paths: Vec<String> = Vec::with_capacity(RIR_SOURCES.len());
    for (_, stem) in RIR_SOURCES {
        let path = data_dir.join(format!("{stem}"));
        paths.push(path.to_str().unwrap().to_owned());
    }
    let (v4, v6) = rir::new(&paths).map_err(|e| e.to_string())?;
    Ok(RirProviders { v4, v6 })
}

pub async fn refresh_once(
    data_dir: &Path,
    client: &reqwest::Client,
) -> Result<RirProviders, BoxError> {
    fs::create_dir_all(data_dir).await?;

    for (url, stem) in RIR_SOURCES {
        let final_path = data_dir.join(format!("{stem}"));
        let tmp_path = data_dir.join(format!("{stem}.tmp"));

        tracing::info!("downloading {url}");

        let response = client.get(*url).send().await?.error_for_status()?;
        let body = response.bytes().await?;

        let mut file = fs::File::create(&tmp_path).await?;
        file.write_all(&body).await?;
        file.flush().await?;
        drop(file);

        fs::rename(&tmp_path, &final_path).await?;
    }

    let paths: Vec<String> = RIR_SOURCES
        .iter()
        .map(|(_, stem)| data_dir.join(format!("{stem}")).to_str().unwrap().to_owned())
        .collect();
    let (v4, v6) = tokio::task::spawn_blocking(move || {
        rir::new(&paths).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| BoxError::from(e))??;

    tracing::info!("parsed new RIR data");

    Ok(RirProviders { v4, v6 })
}


pub async fn refresh_task(
    data_dir: PathBuf,
    state: Arc<crate::AppState>,
    interval: Duration,
) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("failed to build http client: {e}");
            return;
        }
    };

    loop {
        match refresh_once(&data_dir, &client).await {
            Ok(providers) => {
                state.providers.store(Arc::new(providers));
                tracing::info!("RIR data updated");
            }
            Err(e) => {
                tracing::error!("RIR refresh failed, keeping previous data: {e}");
            }
        }
        tokio::time::sleep(interval).await;
    }
}
