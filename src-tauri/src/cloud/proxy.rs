//! Windows-only sync transport. Keep settings out of workspaces and credentials out of URLs.
use super::{auth, bad, client_builder, AppError, Result};
use ::windows::{core::HSTRING, Foundation::Uri, Networking::Connectivity::NetworkInformation};
use reqwest::{blocking::Client, Proxy, Url};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path, time::Duration};

const FILE: &str = "sync-proxy.json";
const HOSTS: [&str; 3] = [
    "identitytoolkit.googleapis.com",
    "securetoken.googleapis.com",
    "firestore.googleapis.com",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "lowercase", deny_unknown_fields)]
pub enum Setting {
    #[default]
    System,
    Direct,
    Manual {
        address: String,
    },
}

fn invalid_address() -> AppError {
    bad("Enter an HTTP or HTTPS proxy with a host and port, without a password, path or query.")
}
fn parse_address(raw: &str, manual: bool) -> Result<Url> {
    let raw = raw.trim();
    if raw.is_empty()
        || raw.len() > 512
        || raw.contains(['@', '\\', '?', '#', '%'])
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid_address());
    }
    let (scheme, authority) = raw.split_once("://").unwrap_or(("http", raw));
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    if authority.contains('/')
        || authority.ends_with(':')
        || (manual
            && !authority
                .rsplit_once(':')
                .is_some_and(|(_, p)| p.parse::<u16>().is_ok_and(|v| v > 0)))
    {
        return Err(invalid_address());
    }
    let url = Url::parse(&format!("{scheme}://{authority}")).map_err(|_| invalid_address())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.port() == Some(0)
        || url.password().is_some()
        || !url.username().is_empty()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid_address());
    }
    Ok(url)
}

fn storage_error() -> AppError {
    bad("Cannot read or save proxy settings. Check the permissions of the app data folder.")
}
pub fn read(folder: &Path) -> Result<Setting> {
    match std::fs::read(folder.join(FILE)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Setting::System),
        Err(_) => Err(storage_error()),
        Ok(data) => {
            let setting: Setting = serde_json::from_slice(&data)
                .map_err(|_| bad("Invalid proxy settings. Choose a connection and save again."))?;
            setting.validate()?;
            Ok(setting)
        }
    }
}
fn detection_error() -> AppError {
    AppError::new(
        "network",
        "Windows could not find an allowed route. Check your connection or set a manual proxy.",
    )
}

fn windows_route(host: &str) -> Result<Option<Url>> {
    // Resolve each origin separately. PAC and VPN bypass rules can differ between services.
    // Only the service origin goes to the resolver, never a token, key or document path.
    let uri = Uri::CreateUri(&HSTRING::from(format!("https://{host}/")))
        .map_err(|_| detection_error())?;
    let config = NetworkInformation::GetProxyConfigurationAsync(&uri)
        .and_then(|operation| operation.join())
        .map_err(|_| detection_error())?;
    let candidates = config.ProxyUris().map_err(|_| detection_error())?;
    let count = candidates.Size().map_err(|_| detection_error())?;
    if count == 0 && config.CanConnectDirectly().map_err(|_| detection_error())? {
        return Ok(None);
    }
    for index in 0..count {
        let raw = candidates
            .GetAt(index)
            .and_then(|uri| uri.RawUri())
            .map_err(|_| detection_error())?;
        if let Ok(url) = parse_address(&raw.to_string_lossy(), false) {
            return Ok(Some(url));
        }
    }
    Err(detection_error())
}

type Routes = Vec<(&'static str, Option<Url>)>;
impl Setting {
    fn validate(&self) -> Result<()> {
        if let Self::Manual { address } = self {
            parse_address(address, true)?;
        }
        Ok(())
    }
    pub fn save(&self, folder: &Path) -> Result<()> {
        self.validate()?;
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(|_| storage_error())?;
        let bytes = serde_json::to_vec(self).map_err(|_| storage_error())?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| storage_error())?;
        file.persist(folder.join(FILE))
            .map_err(|_| storage_error())?;
        Ok(())
    }
    fn routes(&self) -> Result<Routes> {
        HOSTS
            .into_iter()
            .map(|host| {
                let route = match self {
                    Self::Direct => None,
                    Self::Manual { address } => Some(parse_address(address, true)?),
                    Self::System => windows_route(host)?,
                };
                Ok((host, route))
            })
            .collect()
    }
    pub(super) fn client(&self) -> Result<Client> {
        build(self.routes()?)
    }
    pub fn client_for_host(&self, host: &'static str) -> Result<Client> {
        let route = match self {
            Self::Direct => None,
            Self::Manual { address } => Some(parse_address(address, true)?),
            Self::System => windows_route(host)?,
        };
        build(vec![(host, route)])
    }
    pub fn check(&self) -> Result<String> {
        let routes = self.routes()?;
        let proxied = routes.iter().filter(|(_, route)| route.is_some()).count();
        let client = build(routes)?;
        // Anonymous HTTPS probes only. A 404 at a service root is a live TLS endpoint.
        let check = |host: &str| -> Result<()> {
            let service = match host {
                "identitytoolkit.googleapis.com" => "Pairing",
                "securetoken.googleapis.com" => "Token renewal",
                _ => "Workspace sync",
            };
            let res = client
                .head(format!("https://{host}/"))
                .timeout(Duration::from_secs(7))
                .send()
                .map_err(|e| {
                    AppError::new(
                        "network",
                        format!("{service}: {}", auth::network(e).message),
                    )
                })?;
            let code = res.status().as_u16();
            if !matches!(code, 200..=299 | 400 | 401 | 404 | 405) {
                return Err(AppError::new(
                    "network",
                    format!(
                        "{service} returned HTTP {code}. Check the proxy and your network policy."
                    ),
                ));
            }
            Ok(())
        };
        // A slow endpoint should not make the user wait through three timeouts.
        std::thread::scope(|scope| -> Result<()> {
            let checks = HOSTS.map(|host| scope.spawn(move || check(host)));
            for call in checks {
                call.join().map_err(|_| detection_error())??;
            }
            Ok(())
        })?;
        Ok(match proxied {
            0 => "All three services reached directly.",
            3 => "All three services reached through a proxy.",
            _ => "All three services reached. Windows used both direct and proxy connections.",
        }
        .to_owned())
    }
}
fn build(routes: Routes) -> Result<Client> {
    // Explicit routes take precedence over environment variables. Never silently
    // switch to a direct connection after a selected proxy fails.
    let proxy = Proxy::custom(move |url| {
        let host = url.host_str()?;
        routes
            .iter()
            .find(|(name, _)| *name == host)
            .and_then(|(_, route)| route.clone())
    });
    client_builder()
        .no_proxy()
        .proxy(proxy)
        .build()
        .map_err(auth::network)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn proxy_rejects_secrets_and_malformed_addresses() {
        for bad in [
            "",
            "http://",
            "ftp://proxy:80",
            "pc",
            "https://user:pw@pc:443",
            "http://foo:81/path",
            "proxy:0",
            "server:65536",
            "a:8080?token=s",
            "bad host:123",
            "http://pc:80/../",
            "pc:80#fragment",
        ] {
            assert!(parse_address(bad, true).is_err());
        }
        for good in [
            "http://server:80",
            "https://server:443",
            "proxy.example.org:8888",
            "[::1]:8000",
            "127.0.0.1:3128",
        ] {
            assert!(parse_address(good, true).is_ok());
        }
    }

    #[test]
    fn proxy_persists_locally_and_invalid_save_is_non_destructive() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        assert_eq!(read(folder).unwrap(), Setting::System);
        let proxy = Setting::Manual {
            address: "example.invalid:3128".into(),
        };
        proxy.save(folder).unwrap();
        assert_eq!(read(folder).unwrap(), proxy);
        assert!(Setting::Manual {
            address: "user:password@example.invalid:80".into()
        }
        .save(folder)
        .is_err());
        assert_eq!(read(folder).unwrap(), proxy);
        Setting::Direct.save(folder).unwrap();
        assert!(read(folder)
            .unwrap()
            .routes()
            .unwrap()
            .iter()
            .all(|(_, route)| route.is_none()));
        std::fs::write(folder.join(FILE), b"invalid").unwrap();
        assert!(read(folder).is_err());
        Setting::System.save(folder).unwrap();
        assert_eq!(read(folder).unwrap(), Setting::System);
    }

    #[test]
    fn proxy_tunnels_all_three_hosts_and_never_falls_back_on_rejection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let dir = tempfile::tempdir().unwrap();
        let db = crate::repository::open(dir.path()).unwrap();
        Setting::Manual { address }.save(dir.path()).unwrap();
        let http = super::super::client_for(&db, &super::super::Session::default()).unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(8);
            for host in HOSTS {
                let mut stream = loop {
                    if let Ok((stream, _)) = listener.accept() {
                        break stream;
                    }
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Missing proxy request"
                    );
                    thread::sleep(Duration::from_millis(10));
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line.trim(), format!("CONNECT {host}:443 HTTP/1.1"));
                loop {
                    line.clear();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line.trim().is_empty() {
                        break;
                    }
                    assert!(!line.contains("private-fixture"));
                }
                stream
                    .write_all(
                        b"HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\n\r\n",
                    )
                    .unwrap();
            }
        });
        for host in HOSTS {
            let error = http
                .head(format!("https://{host}/"))
                .bearer_auth("private-fixture")
                .send()
                .unwrap_err();
            assert!(auth::network(error).message.contains("authentication"));
        }
        server.join().unwrap();
    }

    #[test]
    #[ignore = "uses the Windows resolver and contacts three public HTTPS service roots"]
    fn proxy_windows_smoke() {
        println!("{}", Setting::System.check().unwrap());
    }
}
