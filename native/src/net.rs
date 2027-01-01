//! Server list download and SA-MP queries.
//!
//! A single thread with a single UDP socket queries every server: replies are
//! matched by address, so no async runtime or per-server socket is needed.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use log::warn;
use serde::Deserialize;
use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

use crate::{system, text};

const API_URL: &str = "https://api.open.mp/servers/full";
const API_TIMEOUT: Duration = Duration::from_secs(30);

/// Many servers never joined the list of open.mp: SAMonitor knows more of them.
/// Only the ones that are online, even if they are empty.
const MONITOR_URL: &str = "https://sam.markski.ar/api/GetFilteredServers?show_empty=1";
/// The list is not worth a longer wait, as most of it comes from open.mp.
const MONITOR_TIMEOUT: Duration = Duration::from_secs(8);

const PING_INTERVAL: Duration = Duration::from_secs(2);
const SELECTED_INTERVAL: Duration = Duration::from_secs(1);
const QUERY_TIMEOUT: Duration = Duration::from_secs(2);
/// Pings without an answer until a server counts as offline: one can get lost.
const OFFLINE_AFTER: u32 = 2;
/// Every how many pings the player count (and the side lists) are refreshed.
const INFO_EVERY_PINGS: u32 = 5;
/// Replies arriving together reach the UI in a single update.
const FLUSH_DELAY: Duration = Duration::from_millis(100);
/// Before entering with a shortcut, where the user is waiting.
const INFO_TIMEOUT: Duration = Duration::from_millis(700);
const INFO_ATTEMPTS: u32 = 3;
const POLL_INTERVAL: Duration = Duration::from_millis(50);

const HEADER: &[u8; 4] = b"SAMP";
const HEADER_LEN: usize = 11;
const UDP_BUFFER_SIZE: usize = 16384;
const MAX_PLAYERS: usize = 1000;
const MAX_RULES: usize = 100;
const MAX_WEBSITE_LEN: usize = 300;

pub struct Server {
    /// IP address, or the name of a saved server that uses one.
    pub host: String,
    pub port: u16,
    /// `None` until the name is resolved.
    pub addr: Option<SocketAddrV4>,
    pub hostname: String,
    pub mode: String,
    pub language: String,
    pub password: bool,
    pub players: u16,
    pub max_players: u16,
    pub omp: bool,
    /// Chosen by open.mp.
    pub partner: bool,
    /// `None` until the server answers, and while it is offline.
    pub ping: Option<u32>,
    pub offline: bool,
    /// Invitation, as the server wrote it.
    pub discord: String,
}

impl Server {
    pub fn key(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

pub struct Info {
    pub password: bool,
    pub players: u16,
    pub max_players: u16,
    pub hostname: String,
    pub mode: String,
    pub language: String,
}

pub enum Reply {
    Ping(u32),
    /// A ping without an answer. Only sent when it matters: for the selected
    /// server, or when there were several in a row and it counts as offline.
    Lost {
        offline: bool,
    },
    Info(Info),
    Players(Vec<(String, i32)>),
    Rules(Vec<(String, String)>),
}

pub enum Command {
    /// Servers on screen: the only ones that are pinged.
    Visible(Vec<SocketAddrV4>),
    Select(Option<SocketAddrV4>),
    /// No network work while the window is minimized.
    Pause(bool),
}

#[derive(Deserialize)]
struct ApiServer {
    core: ApiCore,
    extra: Option<ApiExtra>,
}

#[derive(Deserialize)]
struct ApiExtra {
    discord: Option<String>,
}

#[derive(Deserialize)]
struct ApiCore {
    ip: String,
    #[serde(default)]
    hn: String,
    #[serde(default)]
    gm: String,
    #[serde(default)]
    la: String,
    #[serde(default)]
    pa: bool,
    #[serde(default)]
    pc: u16,
    #[serde(default)]
    pm: u16,
    #[serde(default)]
    omp: bool,
    #[serde(default)]
    pr: bool,
}

pub fn agent(timeout: Option<Duration>) -> ureq::Agent {
    let tls = if system::is_before_windows_10() { own_tls() } else { system_tls() };
    agent_with(tls, timeout)
}

fn agent_with(tls: TlsConfig, timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(API_TIMEOUT))
        .timeout_global(timeout)
        .user_agent("omp-launcher")
        .tls_config(tls)
        .build()
        .into()
}

fn system_tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

/// The secure connections of Windows 7 and 8 are too old for many servers, and
/// their certificates may have never been updated: the launcher has its own.
fn own_tls() -> TlsConfig {
    static CERTIFICATES: OnceLock<Arc<Vec<Certificate<'static>>>> = OnceLock::new();
    let certificates = CERTIFICATES.get_or_init(|| {
        let known = webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter();
        let mut all: Vec<_> = known.map(|der| Certificate::from_der(der)).collect();
        // The ones of the system too: an antivirus may need its own.
        match schannel::cert_store::CertStore::open_current_user("ROOT") {
            Ok(store) => {
                all.extend(store.certs().map(|c| Certificate::from_der(c.to_der()).to_owned()));
            }
            Err(error) => warn!("The certificates of Windows cannot be read: {error}"),
        }
        Arc::new(all)
    });
    // Only because it has no post-quantum algorithms, which these servers do not
    // ask for. The other provider cannot be built with Visual C++ alone.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::Specific(certificates.clone()))
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MonitorServer {
    ip_addr: String,
    name: Option<String>,
    game_mode: Option<String>,
    language: Option<String>,
    #[serde(default)]
    requires_password: bool,
    #[serde(default)]
    players_online: i64,
    #[serde(default)]
    max_players: i64,
    #[serde(default)]
    is_open_mp: bool,
}

/// The public lists together. One of them is enough.
pub fn fetch_servers() -> Result<Vec<Server>, ureq::Error> {
    let (listed, monitored) = std::thread::scope(|scope| {
        let monitored = scope.spawn(fetch_monitored);
        (fetch_listed(), monitored.join())
    });
    let monitored = match monitored {
        Ok(Ok(servers)) => servers,
        Ok(Err(error)) => {
            warn!("Could not load the servers of SAMonitor: {error}");
            Vec::new()
        }
        Err(_) => Vec::new(),
    };
    let listed = match listed {
        Err(error) if monitored.is_empty() => return Err(error),
        Err(error) => {
            warn!("Could not load the servers of open.mp: {error}");
            Vec::new()
        }
        Ok(servers) => servers,
    };
    let mut servers = merge(listed, monitored);
    shuffle(&mut servers);
    Ok(servers)
}

/// The ones in both lists stay as in the first one.
fn merge(mut servers: Vec<Server>, others: Vec<Server>) -> Vec<Server> {
    let mut known: HashSet<_> = servers.iter().map(|server| server.addr).collect();
    servers.extend(others.into_iter().filter(|server| known.insert(server.addr)));
    servers
}

/// Some servers are in the lists with several addresses, which lead to the same
/// place. Keeps only one of them, better if the user already knows it.
pub fn without_repeated(
    mut servers: Vec<Server>,
    is_known: impl Fn(&Server) -> bool,
) -> Vec<Server> {
    let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    // The same one is kept each time, whatever the order of the list.
    let mut order: Vec<usize> = (0..servers.len()).collect();
    order.sort_by_cached_key(|&index| {
        let server = &servers[index];
        (!is_known(server), !server.partner, server.addr)
    });
    let mut kept: HashMap<_, Vec<usize>> = HashMap::new();
    let mut repeated = HashSet::new();
    for index in order {
        let server = &servers[index];
        let similar = kept.entry((plain(&server.hostname), plain(&server.mode))).or_default();
        match similar.iter().find(|&&other| is_same(&servers[other], server)) {
            Some(&other) => {
                // Only one of the lists may know this.
                let (partner, omp) = (server.partner, server.omp);
                servers[other].partner |= partner;
                servers[other].omp |= omp;
                repeated.insert(index);
            }
            None => similar.push(index),
        }
    }
    let mut index = 0..;
    servers.retain(|_| index.next().is_some_and(|index| !repeated.contains(&index)));
    servers
}

/// For two with the same name and mode. The hosting companies give the same
/// ones to many servers, so that is not enough.
fn is_same(one: &Server, other: &Server) -> bool {
    let (Some(first), Some(second)) = (one.addr, other.addr) else { return false };
    let (fewer, more) = (one.players.min(other.players), one.players.max(other.players));
    // Each address was asked at another moment.
    if more - fewer > (more / 5).max(10) {
        return false;
    }
    let is_near =
        first.port() == second.port() && first.ip().octets()[..3] == second.ip().octets()[..3];
    is_near || (fewer > 0 && one.max_players == other.max_players)
}

fn fetch_monitored() -> Result<Vec<Server>, ureq::Error> {
    let list: Vec<MonitorServer> = agent(Some(MONITOR_TIMEOUT))
        .get(MONITOR_URL)
        .header("User-Agent", "omp-launcher")
        .call()?
        .body_mut()
        .read_json()?;
    Ok(list.into_iter().filter_map(MonitorServer::into_server).collect())
}

impl MonitorServer {
    fn into_server(self) -> Option<Server> {
        let addr: SocketAddrV4 = self.ip_addr.parse().ok()?;
        let hostname = self.name.filter(|name| !name.trim().is_empty())?;
        let language = self.language.unwrap_or_default();
        let count = |players: i64| players.clamp(0, u16::MAX.into()) as u16;
        Some(Server {
            host: addr.ip().to_string(),
            port: addr.port(),
            addr: Some(addr),
            hostname: text::repair(&hostname, &language),
            mode: text::repair(&self.game_mode.unwrap_or_default(), &language),
            language: text::repair(&language, &language),
            password: self.requires_password,
            players: count(self.players_online),
            max_players: count(self.max_players),
            omp: self.is_open_mp,
            partner: false,
            ping: None,
            offline: false,
            discord: String::new(),
        })
    }
}

fn fetch_listed() -> Result<Vec<Server>, ureq::Error> {
    let list: Vec<ApiServer> =
        agent(Some(API_TIMEOUT)).get(API_URL).call()?.body_mut().read_json()?;

    let servers = list.into_iter().filter_map(|ApiServer { core, extra }| {
        let addr: SocketAddrV4 = core
            .ip
            .parse()
            .or_else(|_| core.ip.parse::<Ipv4Addr>().map(|ip| SocketAddrV4::new(ip, 7777)))
            .ok()?;
        (!core.hn.is_empty()).then_some(Server {
            host: addr.ip().to_string(),
            port: addr.port(),
            addr: Some(addr),
            hostname: text::repair(&core.hn, &core.la),
            mode: text::repair(&core.gm, &core.la),
            language: text::repair(&core.la, &core.la),
            password: core.pa,
            players: core.pc,
            max_players: core.pm,
            omp: core.omp,
            partner: core.pr,
            ping: None,
            offline: false,
            discord: extra.and_then(|extra| extra.discord).unwrap_or_default(),
        })
    });
    Ok(servers.collect())
}

/// The address of a website written by a server, ready to be opened. Anything
/// that is not a website is left out.
pub fn website(text: &str) -> Option<String> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let rest = match lower.split_once("://") {
        Some(("http" | "https", rest)) => rest,
        Some(_) => return None,
        None => &lower,
    };
    let host = rest.split(['/', '?', '#', ':']).next()?;
    let valid_host = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-');
    let valid = valid_host
        && text.len() <= MAX_WEBSITE_LEN
        && !text.contains(|c: char| c.is_whitespace() || c.is_control() || "\"'<>\\`".contains(c));
    let scheme = if lower.contains("://") { "" } else { "https://" };
    valid.then(|| format!("{scheme}{text}"))
}

/// The first IPv4 address of a server name.
pub fn resolve(host: &str, port: u16) -> Option<SocketAddrV4> {
    (host, port).to_socket_addrs().ok()?.find_map(|addr| match addr {
        SocketAddr::V4(addr) => Some(addr),
        SocketAddr::V6(_) => None,
    })
}

/// The API groups the servers by type. A random order, different each time the
/// launcher opens, mixes them without a pattern and favors none.
fn shuffle(servers: &mut [Server]) {
    // Its keys are random, which saves a dependency.
    let random = RandomState::new();
    servers.sort_by_cached_key(|server| random.hash_one((&server.host, server.port)));
}

struct Pending {
    sent: Instant,
    token: [u8; 4],
}

/// Runs until the command channel closes. `on_replies` receives the replies in
/// batches.
pub fn run(
    commands: Receiver<Command>,
    on_replies: impl Fn(Vec<(SocketAddrV4, Reply)>),
) -> std::io::Result<()> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_read_timeout(Some(POLL_INTERVAL))?;

    let mut visible: Vec<SocketAddrV4> = Vec::new();
    let mut selected: Option<SocketAddrV4> = None;
    let mut paused = false;
    let mut history: HashMap<SocketAddrV4, (Instant, u32)> = HashMap::new();
    let mut pending: HashMap<SocketAddrV4, Pending> = HashMap::new();
    // Pings without an answer since the last one that had it.
    let mut missed: HashMap<SocketAddrV4, u32> = HashMap::new();
    let mut replies: Vec<(SocketAddrV4, Reply)> = Vec::new();
    let mut first_reply = Instant::now();
    let mut buffer = vec![0u8; UDP_BUFFER_SIZE];
    let mut token = 0u32;

    loop {
        // Nothing to receive: wait for a command instead of polling the socket.
        let wait = if pending.is_empty() && replies.is_empty() {
            next_due(&visible, selected, paused, &history)
        } else {
            Duration::ZERO
        };
        let mut next = commands.recv_timeout(wait);
        loop {
            match next {
                Ok(Command::Visible(servers)) => visible = servers,
                Ok(Command::Select(server)) => {
                    selected = server;
                    // Load its players and rules right away.
                    if let Some(addr) = server {
                        history.remove(&addr);
                        pending.remove(&addr);
                    }
                }
                Ok(Command::Pause(value)) => paused = value,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            next = commands.recv_timeout(Duration::ZERO);
        }

        let now = Instant::now();
        for (addr, offline) in expire(&mut pending, &mut missed, now) {
            if !offline && selected != Some(addr) {
                continue;
            }
            if replies.is_empty() {
                first_reply = now;
            }
            replies.push((addr, Reply::Lost { offline }));
        }

        if !paused {
            let extra = selected.filter(|addr| !visible.contains(addr));
            for &addr in visible.iter().chain(&extra) {
                // Still waiting: a slow answer has to be measured too.
                if pending.contains_key(&addr) {
                    continue;
                }
                let is_selected = selected == Some(addr);
                let interval = if is_selected { SELECTED_INTERVAL } else { PING_INTERVAL };
                let count = match history.get(&addr) {
                    Some((last, _)) if now - *last < interval => continue,
                    Some((_, count)) => *count,
                    None => 0,
                };
                history.insert(addr, (now, count.wrapping_add(1)));

                // The ping goes first so the other replies do not delay it.
                token = token.wrapping_add(1);
                let payload = token.to_le_bytes();
                if send(&socket, addr, b'p', &payload).is_ok() {
                    pending.insert(addr, Pending { sent: Instant::now(), token: payload });
                }
                for &kind in extra_queries(count, is_selected) {
                    let _ = send(&socket, addr, kind, &[]);
                }
            }
        }

        if !pending.is_empty() {
            match socket.recv_from(&mut buffer) {
                Ok((len, SocketAddr::V4(from))) => {
                    let known = history.contains_key(&from);
                    let packet = &buffer[..len];
                    if known && len >= HEADER_LEN && packet.starts_with(HEADER) {
                        if let Some(reply) = parse(packet, from, &mut pending) {
                            if matches!(reply, Reply::Ping(_)) {
                                missed.remove(&from);
                            }
                            if replies.is_empty() {
                                first_reply = Instant::now();
                            }
                            replies.push((from, reply));
                        }
                    }
                }
                Ok(_) => {}
                // Windows reports ICMP "port unreachable" of a previous send as
                // ConnectionReset: that server is just offline.
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::ConnectionReset
                    ) => {}
                Err(_) => std::thread::sleep(POLL_INTERVAL),
            }
        }

        if !replies.is_empty() && (pending.is_empty() || first_reply.elapsed() >= FLUSH_DELAY) {
            on_replies(std::mem::take(&mut replies));
        }
    }
}

/// Asks a server only once, apart from the list. `None` if it does not answer.
pub fn ask_info(addr: SocketAddrV4) -> Option<Info> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Nobody else can answer.
    socket.connect(addr).ok()?;
    socket.set_read_timeout(Some(INFO_TIMEOUT)).ok()?;
    let mut buffer = vec![0u8; UDP_BUFFER_SIZE];
    (0..INFO_ATTEMPTS).find_map(|_| {
        send(&socket, addr, b'i', &[]).ok()?;
        let len = socket.recv(&mut buffer).ok()?;
        let packet = &buffer[..len];
        if len < HEADER_LEN || !packet.starts_with(HEADER) {
            return None;
        }
        match parse(packet, addr, &mut HashMap::new()) {
            Some(Reply::Info(info)) => Some(info),
            _ => None,
        }
    })
}

/// What is asked along with a ping, `count` being the ones sent before. Servers
/// stop answering those who ask too much at once, so it is spread out.
fn extra_queries(count: u32, is_selected: bool) -> &'static [u8] {
    match (is_selected, count % INFO_EVERY_PINGS) {
        // Its lists are shown right away.
        (true, 0) if count == 0 => b"cr",
        (true, 1) | (false, 0) => b"i",
        (true, 2) => b"c",
        (true, 3) => b"r",
        _ => b"",
    }
}

/// Forgets the pings that got no answer in time. Returns their servers, and
/// whether they already missed too many.
fn expire(
    pending: &mut HashMap<SocketAddrV4, Pending>,
    missed: &mut HashMap<SocketAddrV4, u32>,
    now: Instant,
) -> Vec<(SocketAddrV4, bool)> {
    let mut lost = Vec::new();
    pending.retain(|addr, query| {
        let waiting = now.saturating_duration_since(query.sent) < QUERY_TIMEOUT;
        if !waiting {
            let count = missed.entry(*addr).or_default();
            *count = count.saturating_add(1);
            lost.push((*addr, *count >= OFFLINE_AFTER));
        }
        waiting
    });
    lost
}

fn next_due(
    visible: &[SocketAddrV4],
    selected: Option<SocketAddrV4>,
    paused: bool,
    history: &HashMap<SocketAddrV4, (Instant, u32)>,
) -> Duration {
    let idle = Duration::from_secs(60);
    if paused {
        return idle;
    }
    let remaining = |addr: &SocketAddrV4, interval: Duration| {
        history
            .get(addr)
            .map_or(Duration::ZERO, |(last, _)| interval.saturating_sub(last.elapsed()))
    };
    visible
        .iter()
        .map(|addr| remaining(addr, PING_INTERVAL))
        .chain(selected.iter().map(|addr| remaining(addr, SELECTED_INTERVAL)))
        .min()
        .unwrap_or(idle)
}

fn send(socket: &UdpSocket, addr: SocketAddrV4, kind: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut packet = Vec::with_capacity(HEADER_LEN + payload.len());
    packet.extend_from_slice(HEADER);
    packet.extend_from_slice(&addr.ip().octets());
    packet.extend_from_slice(&addr.port().to_le_bytes());
    packet.push(kind);
    packet.extend_from_slice(payload);
    socket.send_to(&packet, addr).map(|_| ())
}

fn parse(
    packet: &[u8],
    from: SocketAddrV4,
    pending: &mut HashMap<SocketAddrV4, Pending>,
) -> Option<Reply> {
    let mut data = Reader(&packet[HEADER_LEN..]);
    match packet[HEADER_LEN - 1] {
        b'p' => {
            let query = pending.get(&from)?;
            if data.0.get(..4)? != query.token {
                return None;
            }
            let ping = query.sent.elapsed().as_millis() as u32;
            pending.remove(&from);
            Some(Reply::Ping(ping))
        }
        b'i' => {
            let password = data.u8()? != 0;
            let (players, max_players) = (data.u16()?, data.u16()?);
            let (hostname, mode, language) =
                (data.long_bytes()?, data.long_bytes()?, data.long_bytes()?);
            let language = text::decode(language, &String::from_utf8_lossy(language));
            Some(Reply::Info(Info {
                password,
                players,
                max_players,
                hostname: text::decode(hostname, &language),
                mode: text::decode(mode, &language),
                language,
            }))
        }
        b'c' => {
            let count = data.u16()? as usize;
            if count > MAX_PLAYERS {
                return None;
            }
            (0..count)
                .map(|_| Some((data.text()?, data.u32()? as i32)))
                .collect::<Option<_>>()
                .map(Reply::Players)
        }
        b'r' => {
            let count = data.u16()? as usize;
            if count > MAX_RULES {
                return None;
            }
            (0..count)
                .map(|_| Some((data.text()?, data.text()?)))
                .collect::<Option<_>>()
                .map(Reply::Rules)
        }
        _ => None,
    }
}

/// Bounds-checked reader: packets come from untrusted servers.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        if len > self.0.len() {
            return None;
        }
        let (head, tail) = self.0.split_at(len);
        self.0 = tail;
        Some(head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn text(&mut self) -> Option<String> {
        let len = self.u8()? as usize;
        self.take(len).map(|bytes| text::decode(bytes, ""))
    }

    fn long_bytes(&mut self) -> Option<&'a [u8]> {
        let len = self.u32()? as usize;
        self.take(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
        [&b"SAMP\x7f\0\0\x01\x61\x1e"[..], &[kind], body].concat()
    }

    #[test]
    fn asks_a_server_once() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let SocketAddr::V4(addr) = server.local_addr().unwrap() else { panic!() };
        let answer = std::thread::spawn(move || {
            let mut buffer = [0; 64];
            // The first question is lost.
            server.recv_from(&mut buffer).unwrap();
            let (len, from) = server.recv_from(&mut buffer).unwrap();
            let mut packet = buffer[..len].to_vec();
            packet.extend_from_slice(&[1, 5, 0, 50, 0]);
            for text in ["Name", "Mode", "es"] {
                packet.extend_from_slice(&(text.len() as u32).to_le_bytes());
                packet.extend_from_slice(text.as_bytes());
            }
            server.send_to(&packet, from).unwrap();
        });
        let info = ask_info(addr).unwrap();
        assert!(info.password && info.players == 5 && info.hostname == "Name");
        answer.join().unwrap();
        // Nobody is there anymore.
        assert!(ask_info(addr).is_none());
    }

    #[test]
    #[ignore = "connects to the servers of the launcher"]
    fn connects_in_every_windows() {
        for tls in [system_tls(), own_tls()] {
            let agent = agent_with(tls, Some(API_TIMEOUT));
            for url in [
                API_URL,
                MONITOR_URL,
                "https://api.github.com/zen",
                "https://github.com",
                "https://release-assets.githubusercontent.com",
                "https://download.microsoft.com",
                "https://download.visualstudio.microsoft.com",
            ] {
                match agent.get(url).call() {
                    Ok(_) | Err(ureq::Error::StatusCode(_)) => {}
                    Err(error) => panic!("{url}: {error}"),
                }
            }
            for url in ["https://expired.badssl.com", "https://self-signed.badssl.com"] {
                assert!(agent.get(url).call().is_err(), "{url}");
            }
        }
    }

    #[test]
    fn parses_and_rejects_truncated_packets() {
        let from = "127.0.0.1:7777".parse().unwrap();
        let mut pending = HashMap::new();
        let players = packet(b'c', b"\x01\0\x04Carl\x78\0\0\0");
        match parse(&players, from, &mut pending) {
            Some(Reply::Players(list)) => assert_eq!(list, [("Carl".to_string(), 120)]),
            _ => panic!("players not parsed"),
        }
        for len in HEADER_LEN..players.len() {
            assert!(parse(&players[..len], from, &mut pending).is_none());
        }
        assert!(parse(&packet(b'r', b"\xff\xff"), from, &mut pending).is_none());
    }

    #[test]
    fn joins_the_public_lists() {
        let list = r#"[
            {"ipAddr": "1.2.3.4:7777", "name": "Repeated"},
            {"ipAddr": "1.2.3.4:7778", "name": "New", "playersOnline": -1, "maxPlayers": 99999},
            {"ipAddr": "1.2.3.4:7778", "name": "Twice"},
            {"ipAddr": "a.b:7777", "name": "Not an address"},
            {"ipAddr": "1.2.3.4:7779", "name": null, "language": null}
        ]"#;
        let read = || {
            let list: Vec<MonitorServer> = serde_json::from_str(list).unwrap();
            list.into_iter().filter_map(MonitorServer::into_server).collect::<Vec<_>>()
        };
        let mut listed = read();
        listed.truncate(1);
        listed[0].hostname = "Listed".to_string();
        let servers = merge(listed, read());
        let names: Vec<_> = servers.iter().map(|server| server.hostname.as_str()).collect();
        assert_eq!(names, ["Listed", "New"]);
        assert_eq!((servers[1].players, servers[1].max_players), (0, u16::MAX));
    }

    #[test]
    fn shows_each_server_once() {
        let server = |addr: &str, name: &str, players: u16, max: u16| Server {
            max_players: max,
            players,
            hostname: name.to_string(),
            ..MonitorServer {
                ip_addr: addr.to_string(),
                name: Some("-".to_string()),
                game_mode: Some("Roleplay".to_string()),
                language: None,
                requires_password: false,
                players_online: 0,
                max_players: 0,
                is_open_mp: addr.starts_with('7'),
            }
            .into_server()
            .unwrap()
        };
        let list = || {
            vec![
                server("7.1.1.1:7777", "FZ  Roleplay", 890, 899),
                server("1.1.1.1:7777", "FZ Roleplay", 897, 899),
                // The same name, but clearly another place.
                server("2.1.1.1:7777", "FZ Roleplay", 12, 899),
                server("3.1.1.1:7777", "FZ Roleplay", 897, 500),
                // Empty, with the name of their hosting.
                server("4.1.1.1:7777", "Test", 0, 50),
                server("5.1.1.1:7777", "Test", 0, 50),
                server("5.1.1.1:7778", "Test", 0, 50),
                // Empty, and side by side.
                server("5.1.1.9:7777", "TEST", 0, 60),
            ]
        };
        let shown = |servers: Vec<Server>| {
            servers.iter().map(|server| server.key()).collect::<Vec<_>>().join(" ")
        };
        let others = "2.1.1.1:7777 3.1.1.1:7777 4.1.1.1:7777 5.1.1.1:7777 5.1.1.1:7778";
        let servers = without_repeated(list(), |_| false);
        assert!(servers[0].omp);
        assert_eq!(shown(servers), format!("1.1.1.1:7777 {others}"));
        // The one that the user knows, also in another order.
        let known = |server: &Server| server.key() == "7.1.1.1:7777";
        assert_eq!(shown(without_repeated(list(), known)), format!("7.1.1.1:7777 {others}"));
        let mut reversed = list();
        reversed.reverse();
        assert_eq!(without_repeated(reversed, |_| false).last().unwrap().key(), "1.1.1.1:7777");
    }

    #[test]
    fn only_opens_websites() {
        assert_eq!(website("open.mp").as_deref(), Some("https://open.mp"));
        assert_eq!(website("http://a.b/c?d").as_deref(), Some("http://a.b/c?d"));
        for text in
            ["", "none", "file:///c:/a.exe", "file://a.b/c", "a.b\" c", "javascript:a.b", "C:\\a.b"]
        {
            assert_eq!(website(text), None, "{text}");
        }
    }

    #[test]
    fn ping_needs_the_token_that_was_sent() {
        let from = "127.0.0.1:7777".parse().unwrap();
        let mut pending = HashMap::new();
        pending.insert(from, Pending { sent: Instant::now(), token: [1, 2, 3, 4] });
        assert!(parse(&packet(b'p', &[9, 9, 9, 9]), from, &mut pending).is_none());
        assert!(matches!(
            parse(&packet(b'p', &[1, 2, 3, 4]), from, &mut pending),
            Some(Reply::Ping(_))
        ));
        assert!(pending.is_empty());
    }

    #[test]
    fn queries_are_spread_out() {
        assert_eq!(extra_queries(0, true), b"cr");
        assert!((1..50).all(|count| extra_queries(count, true).len() <= 1));
        for kind in b"icr" {
            let times = (5..10).filter(|&count| extra_queries(count, true).contains(kind)).count();
            assert_eq!(times, 1);
        }
        assert_eq!((0..10).filter(|&count| extra_queries(count, false) == b"i").count(), 2);
    }

    #[test]
    fn offline_after_several_missed_pings() {
        let addr: SocketAddrV4 = "127.0.0.1:7777".parse().unwrap();
        let (mut pending, mut missed) = (HashMap::new(), HashMap::new());
        let sent = Instant::now();
        let mut miss = || {
            pending.insert(addr, Pending { sent, token: [0; 4] });
            assert!(expire(&mut pending, &mut missed, sent).is_empty());
            assert_eq!(pending.len(), 1);
            let lost = expire(&mut pending, &mut missed, sent + QUERY_TIMEOUT);
            assert!(pending.is_empty());
            lost
        };
        for _ in 1..OFFLINE_AFTER {
            assert_eq!(miss(), [(addr, false)]);
        }
        assert_eq!(miss(), [(addr, true)]);
        assert_eq!(miss(), [(addr, true)]);
    }
}
