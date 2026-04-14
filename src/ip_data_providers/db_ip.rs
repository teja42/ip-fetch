use std::{ fs, net, error };
use serde;

use crate::ip_data_providers::generic;

#[derive(serde::Deserialize)]
struct CsvRecord {
	min_ip_addr: String,
	max_ip_addr: String,
	continent_code: String,
	country_code: String,
	state: Option<String>,
	city: Option<String>,
	lat: Option<f32>,
	lon: Option<f32>,
}

#[derive(serde::Deserialize, serde::Serialize, Clone)]
pub struct DbIpData {
	continent_code: String,
	country_code: String,
	state: Option<String>,
	city: Option<String>,
	lat: Option<f32>,
	lon: Option<f32>
}

pub type ProviderDataType = Box<DbIpData>;
pub type V4Provider = generic::GenericProvider<ProviderDataType, net::Ipv4Addr>;
pub type V6Provider = generic::GenericProvider<ProviderDataType, net::Ipv6Addr>;

type V4RangeItem = generic::GenericProviderRangeItem<ProviderDataType, net::Ipv4Addr>;
type V6RangeItem = generic::GenericProviderRangeItem<ProviderDataType, net::Ipv6Addr>;

pub fn new(csv_path: &str) -> Result<(V4Provider, V6Provider), Box<dyn error::Error>>	 {
	if let Err(err) = fs::exists(&csv_path) {
		return Err(Box::new(err));
	};

	let csv_file = fs::File::open(csv_path)?;
	let mut reader = csv::Reader::from_reader(csv_file);

	let mut v4_data: Vec<V4RangeItem> = Vec::new();
	let mut v6_data: Vec<V6RangeItem> = Vec::new();

	for result in reader.deserialize() {
		let record: CsvRecord = result?;

		let is_v4 = match record.min_ip_addr.parse::<net::IpAddr>() {
			Ok(net::IpAddr::V4(_)) => true,
			Ok(net::IpAddr::V6(_)) => false,
			Err(err) => return Err(Box::new(err)),
		};

		let data = DbIpData {
			continent_code: record.continent_code.clone(),
			country_code: record.country_code.clone(),
			state: record.state.clone(),
			city: record.city.clone(),
			lat: record.lat,
			lon: record.lon,
		};

		if is_v4 {
			let min_ip: net::Ipv4Addr = record.min_ip_addr.parse()?;
			let max_ip: net::Ipv4Addr = record.max_ip_addr.parse()?;

			let record = V4RangeItem{
				min_ip,
				max_ip,
				data: Box::new(data),
			};

			v4_data.push(record);
		} else {
			let min_ip: net::Ipv6Addr = record.min_ip_addr.parse()?;
			let max_ip: net::Ipv6Addr = record.max_ip_addr.parse()?;

			let record = V6RangeItem{
				min_ip,
				max_ip,
				data: Box::new(data),
			};

			v6_data.push(record);
		}
	}

	Ok((
		V4Provider::new(v4_data),
		V6Provider::new(v6_data)
	))
}
