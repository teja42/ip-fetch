mod utils {
    use std::net::{ Ipv4Addr, Ipv6Addr };

    pub fn v4_cidr_to_range(cidr: &str) -> Result<(Ipv4Addr, Ipv4Addr), String> {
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

    pub fn v6_cidr_to_range(cidr: &str) -> Result<(Ipv6Addr, Ipv6Addr), String> {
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

        // Work in u128 — IPv6 is exactly 128 bits
        let addr_bits = u128::from(addr);

        let (min_bits, max_bits) = if prefix_len == 0 {
            (0u128, u128::MAX)
        } else {
            let mask = u128::MAX << (128 - prefix_len);
            let min  = addr_bits & mask;
            let max  = min | !mask;
            (min, max)
        };

        Ok((Ipv6Addr::from(min_bits), Ipv6Addr::from(max_bits)))
    }
}
