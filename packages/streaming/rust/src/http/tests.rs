use crate::engine::Engine;
use librqbit::spawn_utils::BlockingSpawner;
use librqbit::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, ListenerOptions, Session, SessionOptions,
};
use std::{net::Ipv4Addr, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_torrent_session_streams_verified_bytes_over_the_compatible_api()
-> anyhow::Result<()> {
    let source = tempfile::tempdir()?;
    let destination = tempfile::tempdir()?;
    let data = (0..512 * 1024)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect::<Vec<_>>();
    let file = source.path().join("fixture.mp4");
    tokio::fs::write(&file, &data).await?;
    let torrent = librqbit::create_torrent(
        &file,
        CreateTorrentOptions {
            piece_length: Some(16 * 1024),
            ..Default::default()
        },
        &BlockingSpawner::new(2),
    )
    .await?;
    let bytes = torrent.as_bytes()?;
    let engine = Engine::new(destination.path().to_owned(), false).await?;
    assert!(
        Engine::new(destination.path().to_owned(), false)
            .await
            .is_err()
    );
    let seeder = Session::new_with_opts(
        source.path().to_owned(),
        SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
                ipv4_only: true,
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await?;
    let seed = seeder
        .add_torrent(
            AddTorrent::from_bytes(bytes.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                output_folder: Some(source.path().to_string_lossy().into_owned()),
                ..Default::default()
            }),
        )
        .await?
        .into_handle()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(20), seed.wait_until_completed()).await??;
    engine
        .api
        .api_add_torrent(
            AddTorrent::from_bytes(bytes),
            Some(AddTorrentOptions {
                overwrite: true,
                only_files: Some(vec![]),
                initial_peers: Some(vec![seeder.listen_addr().unwrap()]),
                ..Default::default()
            }),
        )
        .await?;
    let (url, server) =
        super::bind_scoped(engine.clone(), 0, vec![], Some("fixture-secret".to_owned())).await?;
    let stop = CancellationToken::new();
    let cancel = stop.clone();
    let server = tokio::spawn(async move {
        tokio::select! {result=server=>{result.unwrap();},_=cancel.cancelled()=>{}}
    });
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let settings: serde_json::Value = client
        .get(format!("{url}settings"))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(settings["baseUrl"], url);
    assert_eq!(settings["values"]["proxyStreamsEnabled"], true);
    assert_eq!(
        client
            .post(format!("{url}settings"))
            .json(&settings["values"])
            .send()
            .await?
            .status(),
        200
    );
    assert_eq!(
        client
            .post(format!("{url}settings"))
            .json(&serde_json::json!({"btMaxConnections":81}))
            .send()
            .await?
            .status(),
        400
    );
    let root = url::Url::parse(&url)?.origin().ascii_serialization();
    assert_eq!(
        client
            .get(format!("{root}/settings"))
            .send()
            .await?
            .status(),
        404
    );
    let proxy = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("d", "http://127.0.0.1:11470")
        .finish();
    let denied: serde_json::Value = client
        .get(format!("{url}proxy/{proxy}/"))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(denied["error"], "Private proxy destination");
    let missing: serde_json::Value = client
        .get(format!("{url}{}/stats.json", "0".repeat(40)))
        .send()
        .await?
        .json()
        .await?;
    assert!(missing.is_null());
    assert_eq!(
        client
            .get(format!("{url}settings"))
            .header("Origin", "https://unrelated.example")
            .send()
            .await?
            .status(),
        403
    );
    assert_eq!(
        client
            .get(format!("{url}settings"))
            .header("Host", "rebound.example")
            .send()
            .await?
            .status(),
        403
    );
    let hash = torrent.info_hash().as_string();
    let created: serde_json::Value = client
        .post(format!("{url}create"))
        .json(&serde_json::json!({"blob":hex::encode(torrent.as_bytes()?)}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(created["infoHash"], hash);
    // Exercise an incoming BitTorrent handshake on the engine's own listener.
    let listen = engine.api.session().listen_addr().unwrap();
    let mut peer = tokio::net::TcpStream::connect(listen).await?;
    let mut handshake = vec![19];
    handshake.extend_from_slice(b"BitTorrent protocol");
    handshake.extend_from_slice(&[0; 8]);
    handshake.extend(hex::decode(&hash)?);
    handshake.extend_from_slice(b"-SW0001-012345678901");
    peer.write_all(&handshake).await?;
    let mut answer = [0u8; 68];
    tokio::time::timeout(Duration::from_secs(5), peer.read_exact(&mut answer)).await??;
    assert_eq!(&answer[28..48], &hex::decode(&hash)?);
    drop(peer);
    assert!(tokio::net::UdpSocket::bind(listen).await.is_err());
    let response = client.head(format!("{url}{hash}/0")).send().await?;
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-length"], data.len().to_string());
    assert_eq!(
        engine
            .api
            .mgr_handle(crate::engine::torrent_id(&hash)?)?
            .only_files(),
        Some(vec![])
    );
    let response = client
        .get(format!("{url}{hash}/-1?f=fixture"))
        .header("Range", "bytes=16384-32767")
        .send()
        .await?;
    assert_eq!(response.status(), 206);
    assert_eq!(
        response.headers()["content-range"],
        format!("bytes 16384-32767/{}", data.len())
    );
    assert_eq!(&response.bytes().await?[..], &data[16384..32768]);
    let response = client
        .get(format!("{url}{hash}/0"))
        .header("Range", "bytes=-5")
        .header("If-Range", format!("\"{hash}-0\""))
        .send()
        .await?;
    assert_eq!(response.status(), 206);
    assert_eq!(&response.bytes().await?[..], &data[data.len() - 5..]);
    let response = client
        .get(format!("{url}{hash}/0"))
        .header("Range", "bytes=9999999-")
        .send()
        .await?;
    assert_eq!(response.status(), 416);
    let stats: serde_json::Value = client
        .get(format!("{url}{hash}/0/stats.json"))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(stats["streamLen"], data.len());
    assert_eq!(stats["infoHash"], hash);
    stop.cancel();
    server.await?;
    engine.close().await;
    seeder.stop().await;
    Ok(())
}
