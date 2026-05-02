use crate::ip_data_providers::generic::{GenericProvider, GenericProviderRangeItem, Range};
use serde;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::{error, fmt, fs, io, net};

use std::io::BufRead;
use std::str::FromStr;

#[derive(Clone, serde::Serialize)]
enum Rir {
    Afrinic,
    Apnic,
    Arin,
    Iana,
    Lacnic,
    Ripencc,
}

#[derive(Clone, serde::Serialize)]
pub struct ProviderData {
    country_code: String,
    rir: Rir,
}

pub type Ipv4Provider = GenericProvider<ProviderData, net::Ipv4Addr>;
type Ipv4RangeItem = GenericProviderRangeItem<ProviderData, net::Ipv4Addr>;

pub type Ipv6Provider = GenericProvider<ProviderData, net::Ipv6Addr>;
type Ipv6RangeItem = GenericProviderRangeItem<ProviderData, net::Ipv6Addr>;

#[derive(Debug)]
enum ParseError {
    UnknownRir(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!("{:?}", self))
    }
}

impl error::Error for ParseError {}

pub fn parse_file(
    file_path: &str,
) -> Result<(Vec<Ipv4RangeItem>, Vec<Ipv6RangeItem>), Box<dyn error::Error>> {
    let mut f = fs::File::open(file_path)?;
    let mut reader = io::BufReader::new(f);

    let mut v4_ranges: Vec<Ipv4RangeItem> = Vec::new();
    let mut v6_ranges: Vec<Ipv6RangeItem> = Vec::new();

    let mut did_read_header = false;

    for line in reader.lines() {
        let line = line?;

        if line.starts_with("#") || line.ends_with("summary") {
            continue;
        }

        if !did_read_header {
            did_read_header = true;

            continue;
        }

        let fields: Vec<&str> = line.split("|").collect();
        let fields = fields.as_slice();

        let field_type = fields[2];
        if field_type == "asn" {
            continue;
        }

        let rir = fields[0];
        let country_code = fields[1];
        let start = fields[3];
        let value = fields[4];

        let data = ProviderData {
            country_code: country_code.to_owned(),
            rir: match rir {
                "afrinic" => Rir::Afrinic,
                "apnic" => Rir::Apnic,
                "arin" => Rir::Arin,
                "iana" => Rir::Arin,
                "lacnic" => Rir::Lacnic,
                "ripencc" => Rir::Ripencc,
                x => return Err(Box::new(ParseError::UnknownRir(x.to_owned()))),
            },
        };

        if field_type == "ipv4" {
            let min_ip: net::Ipv4Addr = start
                .parse()
                .expect(format!("Failed to parse: {:?}", start).as_str());
            let max_ip: u32 = u32::from(min_ip) + (value.parse::<u32>()?) - 1;
            let max_ip: net::Ipv4Addr = net::Ipv4Addr::from(max_ip);

            v4_ranges.push(Ipv4RangeItem {
                range: Range { min_ip, max_ip },
                data,
            });
        } else {
            let min_ip: net::Ipv6Addr = start
                .parse()
                .expect(format!("Failed to parse: {:?}", start).as_str());
            let max_ip = v6_cidr_to_range(format!("{}/{}", min_ip, value).as_str())
                .expect(format!("failed to get max_ip from cidr range: {min_ip}").as_str())
                .1;

            v6_ranges.push(Ipv6RangeItem {
                range: Range { min_ip, max_ip },
                data,
            });
        }
    }

    Ok((v4_ranges, v6_ranges))
}

pub fn new(file_paths: &[String]) -> Result<(Ipv4Provider, Ipv6Provider), Box<dyn error::Error>> {
    let mut v4_ranges: Vec<Ipv4RangeItem> = Vec::new();
    let mut v6_ranges: Vec<Ipv6RangeItem> = Vec::new();

    for path in file_paths {
        let (mut v4, mut v6) = parse_file(path)?;

        v4_ranges.append(&mut v4);
        v6_ranges.append(&mut v6);
    }

    let v6_provider = Ipv6Provider::new(v6_ranges);
    let v4_provider = Ipv4Provider::new(v4_ranges);

    Ok((v4_provider, v6_provider))
}

fn v6_cidr_to_range(cidr: &str) -> Result<(Ipv6Addr, Ipv6Addr), String> {
    let (addr_str, prefix_str) = cidr
        .split_once('/')
        .ok_or_else(|| format!("missing '/' in CIDR: {cidr}"))?;

    let prefix_len: u8 = prefix_str
        .parse()
        .map_err(|_| format!("invalid prefix length: {prefix_str}"))?;

    if prefix_len > 128 {
        return Err(format!("prefix length {prefix_len} exceeds 128"));
    }

    let addr = Ipv6Addr::from_str(addr_str)
        .map_err(|e| format!("invalid IPv6 address '{addr_str}': {e}"))?;

    // Work in u128 - IPv6 is exactly 128 bits
    let addr_bits = u128::from(addr);

    let (min_bits, max_bits) = if prefix_len == 0 {
        (0u128, u128::MAX)
    } else {
        let mask = u128::MAX << (128 - prefix_len);
        let min = addr_bits & mask;
        let max = min | !mask;
        (min, max)
    };

    Ok((Ipv6Addr::from(min_bits), Ipv6Addr::from(max_bits)))
}
