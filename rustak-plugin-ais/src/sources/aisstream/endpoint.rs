//! Which service speaks the AISStream.io protocol.
//!
//! The protocol outlives the service that named it: AISStream.io itself stops
//! at the end of 2026, and Open Waters AIS serves the same subscription and the
//! same messages from an address of its own. So the address is a setting, and
//! what this source calls itself follows from it, because the `Source` remark
//! on a track should name whoever the data came from.

use std::net::IpAddr;

use serde::Deserialize;
use tokio_tungstenite::tungstenite::http::Uri;

/// Where the subscription goes when the settings do not say.
const DEFAULT: &str = "wss://stream.aisstream.io/v0/stream";

/// A WebSocket address the subscription, and the key in it, may be sent to.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Endpoint {
    url: String,
    name: String,
}

impl Endpoint {
    /// The address to connect to.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// What to call the service in a log line, on a heartbeat and on a track.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Default for Endpoint {
    fn default() -> Self {
        Self {
            url: DEFAULT.to_string(),
            name: "aisstream.io".to_string(),
        }
    }
}

impl TryFrom<String> for Endpoint {
    type Error = String;

    /// Refuses an address that would send the key in the clear, or that holds a
    /// credential of its own: an address reaches the log, and a key must not.
    fn try_from(url: String) -> Result<Self, String> {
        if url == DEFAULT {
            return Ok(Self::default());
        }

        let uri: Uri = url
            .parse()
            .map_err(|err| format!("the AIS stream url is not a valid address ({err})"))?;
        let host = uri
            .host()
            .filter(|host| !host.is_empty())
            .ok_or("the AIS stream url names no host, such as wss://ais.example.com/v0/stream")?
            .to_string();

        match uri.scheme_str() {
            Some("wss") => {}
            Some("ws") if is_loopback(&host) => {}
            _ => {
                return Err(
                    "the AIS stream url must start with wss://, because the API key is sent \
                     over it (ws:// is accepted for this machine only)"
                        .to_string(),
                );
            }
        }

        if uri.query().is_some() || uri.authority().is_some_and(|a| a.as_str().contains('@')) {
            return Err(
                "the AIS stream url must not hold a query or a credential; the key belongs in \
                 api_key"
                    .to_string(),
            );
        }

        Ok(Self { url, name: host })
    }
}

/// Whether a host is this machine.
fn is_loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_is_named_after_its_address() {
        for (url, name) in [
            (DEFAULT, "aisstream.io"),
            ("wss://ais.openwaters.io/v0/stream", "ais.openwaters.io"),
            ("ws://127.0.0.1:9000/v0/stream", "127.0.0.1"),
            ("ws://[::1]:9000/v0/stream", "[::1]"),
        ] {
            let endpoint = Endpoint::try_from(url.to_string()).expect(url);

            assert_eq!(endpoint.url(), url);
            assert_eq!(endpoint.name(), name);
        }
    }

    #[test]
    fn an_address_that_would_expose_the_key_is_refused() {
        for url in [
            "ws://ais.example.com/v0/stream",
            "https://ais.example.com/v0/stream",
            "ais.example.com",
            "wss://user:hunter2@ais.example.com/v0/stream",
            "wss://ais.example.com/v0/stream?token=hunter2",
            "",
        ] {
            let refused = Endpoint::try_from(url.to_string()).expect_err(url);

            assert!(!refused.contains("hunter2"), "{refused}");
        }
    }
}
