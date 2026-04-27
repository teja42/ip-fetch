use csv;
use serde;
use std::cmp;
use std::fs;
use std::net::Ipv4Addr;

mod ip_data_providers;
mod utils;

pub struct IpV4Data {
    data: Vec<GeoLiteIpV4Range>,
}

#[derive(Debug)]
pub enum LoadError {
    V4CountryBlockNotFound,
    V4CountryBlockOpenError,
    V4CountryBlockParseError,
    V4InvalidCidrNotation,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Clone)]
pub struct GeoLiteIpV4CountryBlocksRecord {
    network: String,
    geoname_id: Option<u64>,
    registered_country_geoname_id: Option<u64>,
    represented_country_geoname_id: Option<u64>,
    is_anonymous_proxy: Option<u8>,
    is_satellite_provider: Option<u8>,
    is_anycast: Option<u8>,
}

#[derive(Debug)]
struct GeoLiteIpV4Range {
    min_addr: Ipv4Addr,
    max_addr: Ipv4Addr,
    data: Box<GeoLiteIpV4CountryBlocksRecord>,
}

impl cmp::PartialEq<Self> for GeoLiteIpV4Range {
    fn eq(&self, other: &Self) -> bool {
        return self.min_addr == other.min_addr && self.max_addr == other.max_addr;
    }
}

impl cmp::Eq for GeoLiteIpV4Range {}

impl cmp::PartialOrd<Self> for GeoLiteIpV4Range {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        let order = if self.min_addr > other.min_addr {
            cmp::Ordering::Greater
        } else if self.min_addr < other.min_addr {
            cmp::Ordering::Less
        } else {
            cmp::Ordering::Equal
        };

        Some(order)
    }
}

impl cmp::Ord for GeoLiteIpV4Range {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        cmp::PartialOrd::partial_cmp(&self, &other).unwrap()
    }
}

impl IpV4Data {
    pub fn new(country_folder_path: &str) -> Result<IpV4Data, LoadError> {
        let country_blocks_csv_path =
            format!("{country_folder_path}/GeoLite2-Country-Blocks-IPv4.csv");

        if let Err(_) = fs::exists(&country_blocks_csv_path) {
            return Err(LoadError::V4CountryBlockNotFound);
        };

        let country_block_csv = match fs::File::open(country_blocks_csv_path) {
            Ok(r) => r,
            Err(_) => {
                return Err(LoadError::V4CountryBlockOpenError);
            }
        };
        let mut reader = csv::Reader::from_reader(country_block_csv);

        let mut data: Vec<GeoLiteIpV4Range> = Vec::new();

        for result in reader.deserialize() {
            let record: GeoLiteIpV4CountryBlocksRecord = match result {
                Ok(r) => r,
                Err(err) => {
                    println!("{err}");

                    return Err(LoadError::V4CountryBlockParseError);
                }
            };

            let (min_addr, max_addr) = match cidr_to_range(&record.network) {
                Err(_) => {
                    return Err(LoadError::V4InvalidCidrNotation);
                }
                Ok(res) => res,
            };
            let range = GeoLiteIpV4Range {
                min_addr,
                max_addr,
                data: Box::new(record),
            };

            data.push(range);
        }

        data.sort();

        Ok(IpV4Data { data })
    }

    pub fn empty() -> Self {
        IpV4Data { data: Vec::new() }
    }

    pub fn get_data_for_ipv4(&self, ip: Ipv4Addr) -> Option<GeoLiteIpV4CountryBlocksRecord> {
        let result = self.data.binary_search_by(|probe| {
            // let min_addr = u32::from(probe.min_addr);
            // let max_addr = u32::from(probe.max_addr);
            // let ip_num = u32::from(ip);

            // println!("min: {} ({}) | max: {} ({}) | ip: {} ({})", min_addr, probe.min_addr, max_addr, probe.max_addr, ip, ip_num);

            if probe.min_addr == ip
                || probe.max_addr == ip
                || (ip > probe.min_addr && ip < probe.max_addr)
            {
                cmp::Ordering::Equal
            } else if probe.min_addr > ip {
                cmp::Ordering::Greater // indicates probe > target
            } else {
                cmp::Ordering::Less
            }
        });

        match result {
            Ok(usize) => Some(*self.data[usize].data.clone()),
            Err(_) => None,
        }
    }
}

fn cidr_to_range(cidr: &str) -> Result<(Ipv4Addr, Ipv4Addr), String> {
    let (ip_str, prefix_len_str) = cidr
        .split_once('/')
        .ok_or_else(|| format!("invalid CIDR notation: '{cidr}'"))?;

    let ip: Ipv4Addr = ip_str
        .parse()
        .map_err(|e| format!("invalid IP address '{ip_str}': {e}"))?;

    let prefix_len: u32 = prefix_len_str
        .parse()
        .map_err(|e| format!("invalid prefix length '{prefix_len_str}': {e}"))?;

    if prefix_len > 32 {
        return Err(format!("prefix length {prefix_len} exceeds maximum of 32"));
    }

    let mask = if prefix_len == 0 {
        0u32
    } else {
        !0u32 << (32 - prefix_len)
    };

    let network = u32::from(ip) & mask;
    let broadcast = network | !mask;

    Ok((Ipv4Addr::from(network), Ipv4Addr::from(broadcast)))
}
