//! A pack behind a link: a `.lata` at an `https` address, downloaded to a temporary file so it
//! opens like one from disk. Any web page can hand lata such a link, so the address is read
//! strictly and the download is capped. Nothing is installed here: the user sees what came
//! and decides.

use std::io::Write;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use steam::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use steam::reqwest::redirect::Policy;
use steam::reqwest::{Client, Url};

use super::Index;

/// The biggest pack a link may bring. Workshop mods travel as references, so only the mods
/// added by hand and the settings weigh anything.
const MAX_BYTES: u64 = 100 * 1024 * 1024;
/// The most a link's pack may unpack to, and the most files it may hold.
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
const MAX_FILES: usize = 50_000;
/// How many times the download may be sent somewhere else.
const MAX_HOPS: usize = 5;
/// The longest address read.
pub const MAX_URL: usize = 2000;

/// A pack downloaded from a link, not opened yet.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub url: String,
    /// The site the link names, shown before anyone trusts the pack.
    pub host: String,
    /// The downloaded file, in the system's temporary folder until [`Fetched::discard`].
    pub path: PathBuf,
    pub index: Index,
    /// How many mods came inside the pack instead of as Workshop references.
    pub loose: usize,
}

impl Fetched {
    /// Removes the downloaded file, once the pack is opened or turned down.
    pub fn discard(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Reads a pack's address. Only `https`, to a site with a name: a bare IP or this computer
/// would let a web page point lata at the user's own network. No sign-in in the address.
pub fn address(text: &str) -> Result<Url, &'static str> {
    let bad = t!("that isn't a pack's address");
    if text.len() > MAX_URL || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad);
    }
    let url = Url::parse(text).map_err(|_| bad)?;
    if url.scheme() != "https" {
        return Err(t!("a pack's link has to start with https"));
    }
    let named = url
        .domain()
        .map(|host| host.trim_end_matches('.'))
        .is_some_and(|host| !host.is_empty() && !host.eq_ignore_ascii_case("localhost"));
    if !named || !url.username().is_empty() || url.password().is_some() {
        return Err(bad);
    }
    Ok(url)
}

/// Whether `ip` is out on the internet: not this computer, the home or office network, a
/// VPN's shared range or anything else only reachable from here.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let shared = ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64;
            !(ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || shared)
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(inner) => public(IpAddr::V4(inner)),
            None => {
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local()
                    || ip.is_multicast())
            }
        },
    }
}

/// Looks names up like the system does, keeping only the answers out on the internet: a name
/// anyone can register may point at this computer or the network it is on.
struct Outside;

impl Resolve for Outside {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::task::spawn_blocking(move || {
                (name.as_str(), 0)
                    .to_socket_addrs()
                    .map(|found| found.collect::<Vec<SocketAddr>>())
            })
            .await??;
            let outside: Vec<SocketAddr> = found.into_iter().filter(|a| public(a.ip())).collect();
            if outside.is_empty() {
                return Err("no address on the internet".into());
            }
            Ok(Box::new(outside.into_iter()) as Addrs)
        })
    }
}

/// Downloads the pack at `url` and reads its index. Wherever the download is sent on to must
/// pass [`address`] too, and every name must lead out to the internet.
pub async fn fetch(url: Url) -> Result<Fetched, String> {
    crate::runtime::spawn(async move {
        let hops = Policy::custom(|attempt| {
            let fine =
                attempt.previous().len() < MAX_HOPS && address(attempt.url().as_str()).is_ok();
            match fine {
                true => attempt.follow(),
                false => attempt.error("the link leads somewhere lata won't follow"),
            }
        });
        let http = steam::http_builder()
            .https_only(true)
            .redirect(hops)
            .dns_resolver(std::sync::Arc::new(Outside))
            .build()
            .map_err(|err| err.to_string())?;
        download(&http, url).await
    })
    .await
    .map_err(|err| err.to_string())?
}

async fn download(http: &Client, url: Url) -> Result<Fetched, String> {
    let host = url.host_str().unwrap_or_default().to_owned();
    let reply = http
        .get(url.clone())
        .header("User-Agent", crate::update::AGENT)
        .send()
        .await
        .map_err(|_| t!("couldn't reach {host}", host = host))?;
    if !reply.status().is_success() {
        return Err(t!(
            "{host} has no pack there ({code})",
            host = host,
            code = reply.status().as_u16()
        ));
    }
    if reply.content_length().is_some_and(|size| size > MAX_BYTES) {
        return Err(t!("the download is bigger than it should be").into());
    }
    let bytes = crate::update::body(reply, MAX_BYTES, |_| {}).await?;
    crate::runtime::blocking(move || {
        let path = temp();
        // `create_new` refuses a name someone else left in the shared temporary folder.
        let opened = std::fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(&bytes))
            .and_then(|()| Ok((super::read(&path)?, super::inside(&path)?)))
            .and_then(|(index, inside)| {
                // Checked before anyone is asked; `import` holds each file to what it says.
                match inside.bytes > MAX_UNPACKED || inside.files > MAX_FILES {
                    true => Err(super::invalid(t!(
                        "it unpacks to more than a link may bring"
                    ))),
                    false => Ok((index, inside.loose)),
                }
            });
        match opened {
            Ok((index, loose)) => Ok(Fetched {
                url: url.into(),
                host,
                path,
                index,
                loose,
            }),
            Err(why) => {
                let _ = std::fs::remove_file(&path);
                Err(why.to_string())
            }
        }
    })
    .await?
}

// ponytail: a lata that is killed with the dialog open leaves its file in the temporary
// folder for the system to clear; sweep old ones at start if they pile up.
fn temp() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "lata-pack-{}-{}.lata",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    std::env::temp_dir().join(name)
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn only_https_addresses_of_named_sites_are_read() {
        let ok = "https://github.com/someone/packs/releases/download/v2/friends.lata";
        assert_eq!(address(ok).unwrap().as_str(), ok);
        for bad in [
            "http://github.com/friends.lata",
            "file:///home/me/friends.lata",
            "https://192.168.1.1/friends.lata",
            "https://[::1]/friends.lata",
            "https://localhost/friends.lata",
            "https://localhost./friends.lata",
            "https://me:secret@github.com/friends.lata",
            "https://github.com/my pack.lata",
            "friends.lata",
            "",
        ] {
            assert!(address(bad).is_err(), "{bad}");
        }
        let long = format!("https://github.com/{}", "a".repeat(MAX_URL));
        assert!(address(&long).is_err());
    }

    #[test]
    fn only_addresses_out_on_the_internet_are_public() {
        for inside in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.100",
            "0.0.0.0",
            "::1",
            "::ffff:192.168.1.1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(!public(inside.parse().unwrap()), "{inside}");
        }
        for outside in ["140.82.112.3", "100.63.0.1", "2606:50c0:8000::154"] {
            assert!(public(outside.parse().unwrap()), "{outside}");
        }
    }

    /// A pack with a Workshop mod as a reference and mods inside it, each at the path given.
    fn pack(loose: &[&str]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("lata.index.json", options).unwrap();
        zip.write_all(
            br#"{"format":1,"game":"projectzomboid","name":"Friends","build":{"branch":"public"},
                "workshop":[{"id":2392709985,"manifest":4123456789012,"title":"Brita","folders":["Brita"]}]}"#,
        )
        .unwrap();
        for path in loose {
            zip.start_file(format!("{path}/42/mod.info"), options)
                .unwrap();
            zip.write_all(b"id=x").unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// Serves `body` once on this computer, at the address returned.
    fn serve(body: Vec<u8>) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 2048]);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        });
        Url::parse(&format!("http://127.0.0.1:{port}/friends.lata")).unwrap()
    }

    fn get(url: Url) -> Result<Fetched, String> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(download(&steam::http(), url))
    }

    #[test]
    fn a_downloaded_pack_is_read_and_its_file_goes_when_discarded() {
        // However a mod's path is spelled, it counts when `import` would unpack it where the
        // game loads mods from.
        let found = get(serve(pack(&[
            "overrides/mods/Local",
            "./overrides/mods/Dotted",
            "overrides//mods/Doubled",
            "overrides/Mods/Capital",
            "overrides/Workshop/Upload",
            "overrides/mods./Dot",
            "overrides/mods /Space",
            "overrides/WORKSH~1/Short",
            "overrides/mod\u{17f}/LongS",
            "overrides/Wor\u{212a}shop/Kelvin",
            "overrides/Lua/NotAMod",
            "elsewhere/mods/NotUnpacked",
        ])))
        .unwrap();
        assert_eq!(found.index.name, "Friends");
        assert_eq!(found.index.workshop.len(), 1);
        assert_eq!(found.loose, 10);
        assert_eq!(found.host, "127.0.0.1");
        assert!(found.path.is_file());
        found.discard();
        assert!(!found.path.exists());
    }

    #[test]
    fn what_isnt_a_pack_is_refused() {
        assert!(get(serve(b"<html>not found</html>".to_vec())).is_err());
    }
}
