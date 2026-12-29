//! Favorites that come from somewhere else: an address written by hand, or a
//! file.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::store::SavedServer;

const DEFAULT_PORT: u16 = 7777;
const MAX_HOST_LEN: usize = 253;

/// Reads `host`, `host:port` or a samp:// link. The text is not trusted.
pub fn parse_address(text: &str) -> Option<(String, u16)> {
    let text = text.trim().to_ascii_lowercase();
    let text = ["samp://", "omp://"].iter().find_map(|s| text.strip_prefix(s)).unwrap_or(&text);
    let text = text.strip_suffix('/').unwrap_or(text);
    let (host, port) = match text.split_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => {
            (host, port.parse().ok().filter(|port| *port != 0)?)
        }
        Some(_) => return None,
        None => (text, DEFAULT_PORT),
    };
    let numeric = host.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
    let valid = if numeric {
        host.parse::<Ipv4Addr>().is_ok()
    } else {
        host.len() <= MAX_HOST_LEN
            && (host == "localhost" || host.contains('.'))
            && host.split('.').all(|part| {
                !part.is_empty()
                    && !part.starts_with('-')
                    && part.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            })
    };
    valid.then(|| (host.to_string(), port))
}

/// The address in a search, with its port if it was written. Most searches are
/// not one, and should not be looked up as if they were.
pub fn searched_address(query: &str) -> Option<(String, Option<u16>)> {
    let (host, port) = parse_address(query)?;
    let last = host.rsplit('.').next()?;
    let is_name = last.len() > 1 && last.chars().all(char::is_alphabetic);
    let has_port = query.trim_end_matches('/').ends_with(&format!(":{port}"));
    (is_name || host.parse::<Ipv4Addr>().is_ok()).then_some((host, has_port.then_some(port)))
}

pub fn server_at(host: String, port: u16) -> SavedServer {
    SavedServer { hostname: format!("{host}:{port}"), host, port, ..Default::default() }
}

/// Same format as the files of the previous launcher.
#[derive(Serialize, Deserialize)]
struct File {
    #[serde(default)]
    version: u32,
    servers: Vec<FileServer>,
}

#[derive(Serialize, Deserialize)]
struct FileServer {
    ip: String,
    port: u16,
    #[serde(default)]
    name: String,
    #[serde(default)]
    password: String,
}

pub fn to_file(favorites: &[SavedServer]) -> serde_json::Result<Vec<u8>> {
    let servers = favorites.iter().map(|server| FileServer {
        ip: server.host.clone(),
        port: server.port,
        name: server.hostname.clone(),
        password: server.password.clone(),
    });
    serde_json::to_vec_pretty(&File { version: 1, servers: servers.collect() })
}

/// `None` when it is not a favorite list. Servers without a valid address are
/// left out.
pub fn from_file(content: &[u8]) -> Option<Vec<SavedServer>> {
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    let file: File = serde_json::from_slice(content).ok()?;
    Some(file.servers.into_iter().filter_map(imported).collect())
}

fn imported(server: FileServer) -> Option<SavedServer> {
    let (host, port) = parse_address(&format!("{}:{}", server.ip.trim(), server.port))?;
    let mut saved = server_at(host, port);
    if !server.name.trim().is_empty() {
        saved.hostname = server.name;
    }
    saved.password = server.password;
    Some(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses() {
        let read = |text| parse_address(text).map(|(host, port)| format!("{host}:{port}"));
        assert_eq!(read(" 127.0.0.1:7778 ").as_deref(), Some("127.0.0.1:7778"));
        assert_eq!(read("Play.Example.com").as_deref(), Some("play.example.com:7777"));
        assert_eq!(read("samp://1.2.3.4:7777/").as_deref(), Some("1.2.3.4:7777"));
        assert_eq!(read("OMP://a-b.c").as_deref(), Some("a-b.c:7777"));
        for text in [
            "",
            ":7777",
            "1.2.3",
            "1.2.3.4:0",
            "1.2.3.4:70000",
            "1.2.3.4:",
            "a.b:77x",
            "a b.c",
            "hello",
            "a.b -z c",
            "a..b",
            "-a.b",
            "http://a.b",
            "1.2.3.4:7777/x",
            "a.b\"",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn tells_addresses_from_other_searches() {
        let port = |query| searched_address(query).map(|(_, port)| port);
        assert_eq!(port("s2.newgamers.es:7777"), Some(Some(7777)));
        assert_eq!(port("samp://1.2.3.4:7778/"), Some(Some(7778)));
        assert_eq!(port("newgamers.es"), Some(None));
        for query in ["", "roleplay", "v1.0", "0.3.7", "rp.", "a b.es", "sa-mp 0.3.dl"] {
            assert_eq!(port(query), None, "{query}");
        }
    }

    #[test]
    fn files_keep_the_servers() {
        let mut server = server_at("a.b".to_string(), 7777);
        server.hostname = "Ñandú".to_string();
        server.password = "x".to_string();
        let file = to_file(std::slice::from_ref(&server)).unwrap();
        assert_eq!(from_file(&file).unwrap(), [server]);
        assert!(from_file(b"{}").is_none());
        assert!(from_file(b"nope").is_none());
    }
}
