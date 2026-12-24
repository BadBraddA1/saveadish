use std::net::{IpAddr, ToSocketAddrs};
use url::Url;

const BLOCKED_HOSTS: [&str; 3] = [
    "localhost",
    "localhost.localdomain",
    "metadata.google.internal",
];

pub fn assert_public_url(raw: &str) -> Result<Url, String> {
    let parsed =
        Url::parse(raw).map_err(|_| "Only http and https links can be imported.".to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Only http and https links can be imported.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Links with a username or password are not imported.".into());
    }
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_matches('.')
        .to_lowercase();
    if host.is_empty() || BLOCKED_HOSTS.contains(&host.as_str()) || host.ends_with(".localhost") {
        return Err("That address is not a public website.".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if blocked_ip(ip) {
            return Err("That address points at a private network, so it was not fetched.".into());
        }
        return Ok(parsed);
    }
    let port = parsed.port_or_known_default().unwrap_or(80);
    let addrs = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| "That website could not be found.".to_string())?;
    let mut found = false;
    for addr in addrs {
        found = true;
        if blocked_ip(addr.ip()) {
            return Err("That address points at a private network, so it was not fetched.".into());
        }
    }
    if !found {
        return Err("That website could not be found.".into());
    }
    Ok(parsed)
}

fn blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.octets()[0] == 0
                || v4.octets()[0] >= 240
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}
