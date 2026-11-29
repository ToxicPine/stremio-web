//! Torrent operations shared by the HTTP and native adapters.
use anyhow::{Context, Result, bail};
use librqbit::api::{TorrentDetailsResponse, TorrentIdOrHash, TorrentStats};
use librqbit::{
    AddTorrent, AddTorrentOptions, Api, ListenerMode, ListenerOptions, Session, SessionOptions,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Weak},
    time::Duration,
};
use tokio::sync::Mutex;

pub struct Engine {
    pub api: Api,
    pub directory: PathBuf,
    _directory_lock: std::fs::File,
    pending: Mutex<HashMap<String, Weak<Mutex<()>>>>,
    selection: Mutex<()>,
}

pub fn torrent_id(hash: &str) -> Result<TorrentIdOrHash> {
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("Invalid torrent info hash");
    }
    TorrentIdOrHash::parse(hash).context("Invalid torrent info hash")
}

impl Engine {
    pub async fn new(directory: PathBuf, network: bool) -> Result<Arc<Self>> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        tokio::fs::create_dir_all(&directory).await?;
        let directory_lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(directory.join(".session.lock"))?;
        directory_lock
            .try_lock()
            .context("Streaming data directory is already in use")?;
        let mut options = SessionOptions {
            disable_local_service_discovery: true,
            peer_limit: Some(80),
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpAndUtp,
                ..Default::default()
            }),
            ..Default::default()
        };
        // Session ownership must not read/write the application's global DHT
        // directory or start UPnP/discovery services as a side effect.
        if let Some(dht) = options.dht.as_mut() {
            dht.persistence = None;
        }
        if !network {
            options.dht = None;
            options.disable_trackers = true;
            options.listen = Some(ListenerOptions {
                mode: ListenerMode::TcpAndUtp,
                listen_addr: (std::net::Ipv4Addr::LOCALHOST, 0).into(),
                ipv4_only: true,
                ..Default::default()
            });
        }
        let session = Session::new_with_opts(directory.clone(), options).await?;
        Ok(Arc::new(Self {
            api: Api::new(session, None),
            directory,
            _directory_lock: directory_lock,
            pending: Mutex::new(HashMap::new()),
            selection: Mutex::new(()),
        }))
    }

    pub async fn add_bytes(&self, bytes: Vec<u8>) -> Result<TorrentDetailsResponse> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
            bail!("Invalid torrent file size");
        }
        let hash = librqbit_core::torrent_metainfo::torrent_from_bytes(&bytes)?
            .info_hash
            .as_string();
        let added = self
            .api
            .api_add_torrent(
                AddTorrent::from_bytes(bytes),
                Some(AddTorrentOptions {
                    overwrite: true,
                    sub_folder: Some(hash),
                    only_files: Some(vec![]),
                    ..Default::default()
                }),
            )
            .await?;
        Ok(added.details)
    }

    pub async fn torrent(&self, hash: &str, trackers: &[String]) -> Result<TorrentDetailsResponse> {
        let id = torrent_id(hash)?;
        if let Ok(details) = self.api.api_torrent_details(id) {
            if details.files.is_some() {
                return Ok(details);
            }
        }
        let lock = {
            let mut pending = self.pending.lock().await;
            pending.retain(|_, value| value.strong_count() > 0);
            if let Some(lock) = pending.get(hash).and_then(Weak::upgrade) {
                lock
            } else {
                let lock = Arc::new(Mutex::new(()));
                pending.insert(hash.to_owned(), Arc::downgrade(&lock));
                lock
            }
        };
        let _guard = lock.lock().await;
        if let Ok(details) = self.api.api_torrent_details(id) {
            if details.files.is_some() {
                return Ok(details);
            }
        }
        let mut magnet = url::Url::parse("magnet:?")?;
        magnet
            .query_pairs_mut()
            .append_pair("xt", &format!("urn:btih:{hash}"));
        for tracker in trackers {
            let tracker = tracker.strip_prefix("tracker:").unwrap_or(tracker);
            if let Ok(url) = url::Url::parse(tracker) {
                if matches!(url.scheme(), "http" | "https" | "udp") {
                    magnet.query_pairs_mut().append_pair("tr", url.as_str());
                }
            }
        }
        let request = self.api.api_add_torrent(
            AddTorrent::from_url(magnet.to_string()),
            Some(AddTorrentOptions {
                overwrite: true,
                sub_folder: Some(hash.to_ascii_lowercase()),
                only_files: Some(vec![]),
                ..Default::default()
            }),
        );
        let result = tokio::time::timeout(Duration::from_secs(90), request)
            .await
            .context("Torrent metadata timed out")??;
        Ok(result.details)
    }

    pub async fn select_file(
        &self,
        hash: &str,
        index: i32,
        trackers: &[String],
        must_include: &[String],
    ) -> Result<(usize, TorrentDetailsResponse)> {
        let details = self.torrent(hash, trackers).await?;
        let files = details
            .files
            .as_ref()
            .context("Torrent metadata is not ready")?;
        let selected = if index == -1 {
            let matching = files
                .iter()
                .enumerate()
                .filter(|(_, file)| {
                    must_include
                        .iter()
                        .all(|part| file.name.to_lowercase().contains(&part.to_lowercase()))
                })
                .collect::<Vec<_>>();
            matching
                .iter()
                .copied()
                .filter(|(_, file)| {
                    let extension = std::path::Path::new(&file.name)
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    matches!(
                        extension.as_str(),
                        "mp4" | "mkv" | "webm" | "mov" | "avi" | "ts" | "m4v"
                    )
                })
                .max_by_key(|(_, file)| file.length)
                .or_else(|| matching.iter().copied().max_by_key(|(_, file)| file.length))
                .map(|(i, _)| i)
                .context("Torrent has no matching files")?
        } else {
            usize::try_from(index).context("Invalid file index")?
        };
        if selected >= files.len() {
            bail!("Torrent file does not exist");
        }
        Ok((selected, details))
    }

    pub async fn activate_file(&self, hash: &str, selected: usize) -> Result<()> {
        let id = torrent_id(hash)?;
        let handle = self.api.mgr_handle(id)?;
        handle.wait_until_initialized().await?;
        let _selection = self.selection.lock().await;
        let Some(included) = handle.only_files() else {
            return Ok(());
        };
        let mut included: HashSet<usize> = included.into_iter().collect();
        if included.contains(&selected) {
            return Ok(());
        }
        included.insert(selected);
        self.api
            .api_torrent_action_update_only_files(id, &included)
            .await?;
        Ok(())
    }

    pub fn stats(&self, hash: &str) -> Result<TorrentStats> {
        Ok(self.api.api_stats_v1(torrent_id(hash)?)?)
    }
    pub async fn close(&self) {
        self.api.session().stop().await;
    }
}
