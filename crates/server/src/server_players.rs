//! The dedicated server's lists of names: the banned players and addresses, the operators and the white-list, each
//! kept in a file of one name a line next to `server.properties` (Java: the list half of
//! `net.minecraft.server.ServerPlayers`; its player half is [`crate::server::MinecraftServer`] and [`crate::hub`]).
//!
//! Each list is a Java `HashSet<String>`, and the files list the names in its order, so the sets keep Java's layout
//! (`pc_nbt`'s `JavaHashMap`). The names are kept in lower case, but for one b1.7.3 quirk: a name the white-list
//! command adds or removes is taken as given, and the command lowers it first.

use crate::net::{LoginRequest, LoginVerdict};
use pc_nbt::java_hash_map::JavaHashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

/// One list and its file.
pub struct NameList {
    names: JavaHashMap<()>,
    file: PathBuf,
    /// What the warnings call it. b1.7.3 called the operators' list the ip ban list there.
    what: &'static str,
}

impl NameList {
    fn new(file: PathBuf, what: &'static str) -> Self {
        NameList { names: JavaHashMap::new(), file, what }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub fn insert(&mut self, name: String) {
        self.names.insert(name.into(), ());
    }

    pub fn remove(&mut self, name: &str) {
        self.names.remove(name);
    }

    /// The names in the set's order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|(k, _)| k)
    }

    /// `clear()`, which keeps the table as Java's does.
    fn clear(&mut self) {
        let names: Vec<String> = self.iter().map(str::to_owned).collect();
        for n in names {
            self.names.remove(&n);
        }
    }

    /// `loadBans()` and the others: each line trimmed and lowered. A missing file is a warning, as in Java.
    pub fn load(&mut self) {
        self.clear();
        match std::fs::read_to_string(&self.file) {
            Ok(text) => {
                for line in java_lines(&text) {
                    self.insert(line.trim_matches(|c: char| c <= ' ').to_lowercase());
                }
            }
            Err(e) => tracing::warn!("Failed to load {}: {e}", self.what),
        }
    }

    /// `saveBans()` and the others: one name a line, in the set's order.
    pub fn save(&self) {
        let nl = if cfg!(windows) { "\r\n" } else { "\n" };
        let text: String = self.iter().map(|n| format!("{n}{nl}")).collect();
        if let Err(e) = std::fs::write(&self.file, text) {
            tracing::warn!("Failed to save {}: {e}", self.what);
        }
    }
}

/// `BufferedReader.readLine()`: lines end at `\n`, `\r` or `\r\n`, and a last line without an end still counts.
fn java_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        match rest.find(['\n', '\r']) {
            Some(at) => {
                lines.push(&rest[..at]);
                let skip = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
                rest = &rest[at + skip..];
            }
            None => {
                lines.push(rest);
                rest = "";
            }
        }
    }
    lines
}

/// See the module docs.
pub struct PlayerLists {
    pub bans: NameList,
    pub ip_bans: NameList,
    pub ops: NameList,
    pub white_list: NameList,
    /// `white-list` as it was at the start. b1.7.3 never read it again: the white-list command's `on` and `off`
    /// change the file and take hold at the next start.
    white_list_on: bool,
}

impl PlayerLists {
    /// The lists in `dir`, read and then written back (which makes the files that are missing).
    pub fn load(dir: &Path, white_list_on: bool) -> Self {
        let mut lists = PlayerLists {
            bans: NameList::new(dir.join("banned-players.txt"), "ban list"),
            ip_bans: NameList::new(dir.join("banned-ips.txt"), "ip ban list"),
            ops: NameList::new(dir.join("ops.txt"), "ip ban list"),
            white_list: NameList::new(dir.join("white-list.txt"), "white-list"),
            white_list_on,
        };
        lists.bans.load();
        lists.ip_bans.load();
        lists.ops.load();
        lists.white_list.load();
        lists.bans.save();
        lists.ip_bans.save();
        lists.ops.save();
        lists.white_list.save();
        lists
    }

    /// `ban(name)`.
    pub fn ban(&mut self, name: &str) {
        self.bans.insert(name.to_lowercase());
        self.bans.save();
    }

    /// `pardon(name)`.
    pub fn pardon(&mut self, name: &str) {
        self.bans.remove(&name.to_lowercase());
        self.bans.save();
    }

    /// `banIp(ip)`.
    pub fn ban_ip(&mut self, ip: &str) {
        self.ip_bans.insert(ip.to_lowercase());
        self.ip_bans.save();
    }

    /// `pardonIp(ip)`.
    pub fn pardon_ip(&mut self, ip: &str) {
        self.ip_bans.remove(&ip.to_lowercase());
        self.ip_bans.save();
    }

    /// `op(name)`.
    pub fn op(&mut self, name: &str) {
        self.ops.insert(name.to_lowercase());
        self.ops.save();
    }

    /// `deop(name)`.
    pub fn deop(&mut self, name: &str) {
        self.ops.remove(&name.to_lowercase());
        self.ops.save();
    }

    /// `addToWhiteList(name)`: as given.
    pub fn add_to_white_list(&mut self, name: &str) {
        self.white_list.insert(name.to_owned());
        self.white_list.save();
    }

    /// `removeFromWhiteList(name)`: as given.
    pub fn remove_from_white_list(&mut self, name: &str) {
        self.white_list.remove(name);
        self.white_list.save();
    }

    /// `reloadWhiteList()`.
    pub fn reload_white_list(&mut self) {
        self.white_list.load();
    }

    /// `mayJoin(name)`: with the white-list on, operators and the white-listed only.
    pub fn may_join(&self, name: &str) -> bool {
        let name = name.trim_matches(|c: char| c <= ' ').to_lowercase();
        !self.white_list_on || self.ops.contains(&name) || self.white_list.contains(&name)
    }

    /// `isOp(name)`.
    pub fn is_op(&self, name: &str) -> bool {
        self.ops.contains(&name.trim_matches(|c: char| c <= ' ').to_lowercase())
    }

    /// The list half of `login(pendingConnection, name)`: a banned name, then the white-list, then a banned address.
    /// The server checks its count and the names already on afterwards.
    pub fn check(&self, request: &LoginRequest) -> LoginVerdict {
        let name = &request.username;
        if self.bans.contains(&name.trim_matches(|c: char| c <= ' ').to_lowercase()) {
            return LoginVerdict::Refuse("You are banned from this server!".into());
        }
        if !self.may_join(name) {
            return LoginVerdict::Refuse("You are not white-listed on this server!".into());
        }
        if let Some(address) = request.address
            && self.ip_bans.contains(&java_ip_text(address))
        {
            return LoginVerdict::Refuse("Your IP address is banned from this server!".into());
        }
        LoginVerdict::Accept
    }
}

/// The address as b1.7.3 cut it out of the socket's `toString()` ("/1.2.3.4:5678"): from after the slash to the
/// first colon. That is the dotted address for IPv4; for IPv6, whose text Java writes in full groups without leading
/// zeros, only the first group is left (every local `::1` client is "0").
pub fn java_ip_text(address: SocketAddr) -> String {
    match address.ip() {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => format!("{:x}", ip.segments()[0]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pc-server-lists-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn request(name: &str, address: &str) -> LoginRequest {
        LoginRequest { username: name.into(), address: Some(address.parse().unwrap()) }
    }

    #[test]
    fn bans_ops_and_the_white_list() {
        let dir = dir("login");
        std::fs::write(dir.join("ops.txt"), "  Admin \r\nother\n").unwrap();
        let mut lists = PlayerLists::load(&dir, true);
        for f in ["banned-players.txt", "banned-ips.txt", "ops.txt", "white-list.txt"] {
            assert!(dir.join(f).exists(), "{f} is made");
        }
        assert!(lists.is_op("ADMIN"));
        assert_eq!(lists.check(&request("admin", "1.2.3.4:5")), LoginVerdict::Accept);
        let refused = |r: &str| LoginVerdict::Refuse(r.into());
        assert_eq!(lists.check(&request("Steve", "1.2.3.4:5")), refused("You are not white-listed on this server!"));
        lists.add_to_white_list("steve");
        assert_eq!(lists.check(&request("Steve", "1.2.3.4:5")), LoginVerdict::Accept);
        lists.ban_ip("1.2.3.4");
        assert_eq!(lists.check(&request("Steve", "1.2.3.4:5")), refused("Your IP address is banned from this server!"));
        lists.ban("STEVE");
        assert_eq!(lists.check(&request("Steve", "9.9.9.9:5")), refused("You are banned from this server!"));
        lists.pardon("steve");
        lists.pardon_ip("1.2.3.4");
        assert_eq!(lists.check(&request("Steve", "1.2.3.4:5")), LoginVerdict::Accept);

        let again = PlayerLists::load(&dir, false);
        assert!(again.white_list.contains("steve") && again.is_op("other"));
        assert!(!again.bans.contains("steve"));
        assert!(again.may_join("anyone"), "the white-list is off");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The file lists the names in Java's `HashSet` order, by bucket: "aa" (hash 3104) is in bucket 0, "a" (97) in
    /// 1 and "b" (98) in 2.
    #[test]
    fn files_list_names_in_java_order() {
        let dir = dir("order");
        let mut lists = PlayerLists::load(&dir, false);
        for name in ["b", "a", "aa"] {
            lists.op(name);
        }
        let text = std::fs::read_to_string(dir.join("ops.txt")).unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), ["aa", "a", "b"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn addresses_as_java_cut_them() {
        assert_eq!(java_ip_text("127.0.0.1:25565".parse().unwrap()), "127.0.0.1");
        assert_eq!(java_ip_text("[::1]:25565".parse().unwrap()), "0");
        assert_eq!(java_ip_text("[fe80::1]:25565".parse().unwrap()), "fe80");
    }
}
