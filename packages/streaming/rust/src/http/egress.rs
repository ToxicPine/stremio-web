//! Proxy DNS answers are checked and handed directly to the connector. Checking
//! a hostname separately and letting the client resolve again permits rebinding.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::{net::IpAddr, sync::Arc, time::Duration};

fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !ip.is_private()
                && !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_documentation()
                && a != 0
                && a < 224
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 192 && b == 0 && c == 0)
                && !(a == 198 && (b == 18 || b == 19))
        }
        IpAddr::V6(ip) => {
            if let Some(ip) = ip.to_ipv4_mapped() {
                return public_address(IpAddr::V4(ip));
            }
            let segments = ip.segments();
            if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                let bytes = ip.octets();
                return public_address(
                    std::net::Ipv4Addr::new(bytes[12], bytes[13], bytes[14], bytes[15]).into(),
                );
            }
            segments[0] & 0xe000 == 0x2000
                && !(segments[0] == 0x2001 && (segments[1] < 0x200 || segments[1] == 0xdb8))
                && segments[0] != 0x2002
        }
    }
}

pub(super) fn check_url(url: &url::Url) -> anyhow::Result<()> {
    anyhow::ensure!(
        matches!(url.scheme(), "http" | "https"),
        "Unsupported proxy protocol"
    );
    match url.host() {
        Some(url::Host::Ipv4(ip)) => {
            anyhow::ensure!(public_address(ip.into()), "Private proxy destination")
        }
        Some(url::Host::Ipv6(ip)) => {
            anyhow::ensure!(public_address(ip.into()), "Private proxy destination")
        }
        Some(url::Host::Domain(_)) => {}
        None => anyhow::bail!("Missing proxy host"),
    }
    Ok(())
}

struct PublicResolver;
impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| public_address(address.ip()))
                .collect::<Vec<_>>();
            if addresses.is_empty() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Private proxy destination",
                )
                .into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

pub(super) fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(PublicResolver))
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("Too many redirects");
            }
            if let Err(error) = check_url(attempt.url()) {
                return attempt.error(error);
            }
            attempt.follow()
        }))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn rejects_private_literals_and_dns_answers() {
        for url in [
            "http://127.0.0.1",
            "http://169.254.169.254",
            "http://10.1.2.3",
            "http://[::1]",
            "http://[::ffff:127.0.0.1]",
            "http://100.96.82.8",
        ] {
            assert!(check_url(&url::Url::parse(url).unwrap()).is_err());
        }
        assert!(
            PublicResolver
                .resolve("localhost".parse().unwrap())
                .await
                .is_err()
        );
        assert!(check_url(&url::Url::parse("https://example.com").unwrap()).is_ok());
        assert!(check_url(&url::Url::parse("https://1.1.1.1").unwrap()).is_ok());
        assert!(check_url(&url::Url::parse("https://[64:ff9b::101:101]").unwrap()).is_ok());
        assert!(check_url(&url::Url::parse("https://[64:ff9b::7f00:1]").unwrap()).is_err());
    }
}
