// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The proxies that the administrator trusts, and the client address behind them.

use std::net::IpAddr;

use axum::http::HeaderMap;

/// Most proxies in the list.
const MOST: usize = 50;
/// The header a proxy adds the address of its own client to.
const FORWARDED_FOR: &str = "x-forwarded-for";

/// A list of IP addresses separated by commas; empty entries are ignored.
pub fn parse_proxies(list: &str) -> Result<Vec<IpAddr>, &'static str> {
    let addresses = list
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry
                .parse::<IpAddr>()
                .map(|address| address.to_canonical())
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "give IP addresses separated by commas")?;
    if addresses.len() > MOST {
        return Err("at most 50 addresses are accepted");
    }
    Ok(addresses)
}

/// The address of the client. A request from a trusted proxy is judged by the last address of
/// `X-Forwarded-For` that is not a trusted proxy itself: entries further left were sent by the
/// client and prove nothing. The header of any other sender is ignored.
pub fn client_address(peer: IpAddr, headers: &HeaderMap, trusted: &[IpAddr]) -> IpAddr {
    let peer = peer.to_canonical();
    if !trusted.contains(&peer) {
        return peer;
    }
    let entries: Vec<&str> = headers
        .get_all(FORWARDED_FOR)
        .iter()
        .flat_map(|value| value.to_str().unwrap_or("?").split(','))
        .collect();
    for entry in entries.iter().rev() {
        match entry.trim().parse::<IpAddr>() {
            Ok(address) if trusted.contains(&address.to_canonical()) => {}
            Ok(address) => return address.to_canonical(),
            // What cannot be read ends the chain that can be believed.
            Err(_) => break,
        }
    }
    peer
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-156
    #[test]
    fn a_forwarded_address_counts_only_from_a_trusted_proxy() {
        let ip = |text: &str| text.parse::<IpAddr>().unwrap();
        let trusted = parse_proxies(" 10.0.0.1 , ::ffff:10.0.0.2,, ").unwrap();
        assert_eq!(trusted, [ip("10.0.0.1"), ip("10.0.0.2")]);
        assert!(parse_proxies("").unwrap().is_empty());
        assert!(parse_proxies("proxy.example").is_err());
        assert!(parse_proxies("10.0.0.0/8").is_err());
        assert!(parse_proxies(&"10.0.0.1,".repeat(51)).is_err());
        let headers = |values: &[&str]| {
            let mut headers = HeaderMap::new();
            for value in values {
                headers.append(FORWARDED_FOR, value.parse().unwrap());
            }
            headers
        };
        let forwarded = headers(&["198.51.100.9, 203.0.113.5", "10.0.0.2"]);
        let from = |peer: &str, headers: &HeaderMap, trusted: &[IpAddr]| {
            client_address(ip(peer), headers, trusted)
        };
        // The rightmost entry that is not a proxy, across several headers.
        assert_eq!(from("10.0.0.1", &forwarded, &trusted), ip("203.0.113.5"));
        assert_eq!(
            from("::ffff:10.0.0.1", &forwarded, &trusted),
            ip("203.0.113.5")
        );
        // Any other sender, and an empty list: the header is ignored.
        assert_eq!(from("192.0.2.7", &forwarded, &trusted), ip("192.0.2.7"));
        assert_eq!(from("10.0.0.1", &forwarded, &[]), ip("10.0.0.1"));
        // Nothing usable: the proxy itself.
        for bad in [&[][..], &["unknown"], &["203.0.113.5, junk"], &["10.0.0.2"]] {
            assert_eq!(
                from("10.0.0.1", &headers(bad), &trusted),
                ip("10.0.0.1"),
                "{bad:?}"
            );
        }
    }
}
