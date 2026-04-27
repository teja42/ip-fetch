use std::{cmp, net};

pub struct GenericProvider<T, P: IpAddress> {
    data: Vec<GenericProviderRangeItem<T, P>>,
}

impl<T: Clone, P: IpAddress> GenericProvider<T, P> {
    pub fn new(mut data: Vec<GenericProviderRangeItem<T, P>>) -> GenericProvider<T, P> {
        data.sort();

        GenericProvider { data }
    }

    pub fn get_data(&self, ip: P) -> Option<T> {
        let result = self.data.binary_search_by(|probe| {
            // let min_ip = u32::from(probe.min_ip);
            // let max_ip = u32::from(probe.max_ip);
            // let ip_num = u32::from(ip);

            // println!("min: {} ({}) | max: {} ({}) | ip: {} ({})", min_ip, probe.min_ip, max_ip, probe.max_ip, ip, ip_num);

            if probe.min_ip == ip || probe.max_ip == ip || (ip > probe.min_ip && ip < probe.max_ip)
            {
                cmp::Ordering::Equal
            } else if probe.min_ip > ip {
                cmp::Ordering::Greater // indicates probe > target
            } else {
                cmp::Ordering::Less
            }
        });

        match result {
            Ok(usize) => Some(self.data[usize].data.clone()),
            Err(_) => None,
        }
    }
}

pub trait IpAddress: cmp::PartialEq + cmp::PartialOrd {}
impl IpAddress for net::Ipv4Addr {}
impl IpAddress for net::Ipv6Addr {}

pub struct GenericProviderRangeItem<T, P: IpAddress> {
    pub min_ip: P,
    pub max_ip: P,
    pub data: T,
}

impl<T, P: IpAddress> cmp::PartialEq<Self> for GenericProviderRangeItem<T, P> {
    fn eq(&self, other: &Self) -> bool {
        return self.min_ip == other.min_ip && self.max_ip == other.max_ip;
    }
}

impl<T, P: IpAddress> cmp::Eq for GenericProviderRangeItem<T, P> {}

impl<T, P: IpAddress> cmp::PartialOrd<Self> for GenericProviderRangeItem<T, P> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        let order = if self.min_ip > other.min_ip {
            cmp::Ordering::Greater
        } else if self.min_ip < other.min_ip {
            cmp::Ordering::Less
        } else {
            cmp::Ordering::Equal
        };

        Some(order)
    }
}

impl<T, P: IpAddress> cmp::Ord for GenericProviderRangeItem<T, P> {
    fn cmp(&self, other: &GenericProviderRangeItem<T, P>) -> cmp::Ordering {
        self.partial_cmp(other).unwrap()
    }
}
