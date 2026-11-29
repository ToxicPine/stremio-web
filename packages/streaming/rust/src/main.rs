use stremio_streaming::{engine::Engine, http};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let directory = std::env::var_os("STREMIO_DATA_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_DATA_HOME")
                .map(std::path::PathBuf::from)
                .or_else(|| std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from))
                .or_else(|| {
                    std::env::var_os("HOME")
                        .map(|path| std::path::PathBuf::from(path).join(".local/share"))
                })
                .map(|path| path.join("stremio-web/streaming"))
        })
        .ok_or_else(|| anyhow::anyhow!("Set STREMIO_DATA_DIR"))?;
    let port = std::env::var("STREMIO_STREAMING_PORT")
        .unwrap_or_else(|_| "11470".to_owned())
        .parse::<u16>()?;
    let engine = Engine::new(directory, true).await?;
    let origins = std::env::var("STREMIO_WEB_ORIGIN")
        .ok()
        .into_iter()
        .collect();
    let (url, server) = http::bind_with_origins(engine.clone(), port, origins).await?;
    println!("Streaming: {url}");
    #[cfg(unix)]
    let stop = async {
        let mut signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {result=tokio::signal::ctrl_c()=>result,_=signal.recv()=>Ok(())}
    };
    #[cfg(not(unix))]
    let stop = tokio::signal::ctrl_c();
    tokio::select! {result=server=>{result?;},result=stop=>{result?;}}
    engine.close().await;
    Ok(())
}
