//! In-process FFmpeg API. No command line, subprocess, or HTTP server crosses FFI.
use ffmpeg_next as ffmpeg;
use std::sync::OnceLock;

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MediaError {
    #[error("{reason}")]
    Failed { reason: String },
}
fn failed(error: impl ToString) -> MediaError {
    MediaError::Failed {
        reason: error.to_string(),
    }
}
fn initialize() -> Result<(), MediaError> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| ffmpeg::init().map_err(|error| error.to_string()))
        .clone()
        .map_err(failed)
}

#[derive(uniffi::Record, serde::Serialize)]
pub struct MediaStream {
    pub index: u32,
    pub kind: String,
    pub codec: String,
}
#[derive(uniffi::Record, serde::Serialize)]
pub struct MediaInfo {
    pub format: String,
    pub duration_us: Option<u64>,
    pub streams: Vec<MediaStream>,
}

#[uniffi::export]
pub fn probe_media_json(path: String) -> Result<String, MediaError> {
    serde_json::to_string(&probe_media(path)?).map_err(failed)
}

/// File paths are supplied by the platform (e.g. its private cache directory).
/// Android content:// access remains the platform's responsibility.
#[uniffi::export]
pub fn probe_media(path: String) -> Result<MediaInfo, MediaError> {
    initialize()?;
    let input = ffmpeg::format::input(&path).map_err(failed)?;
    Ok(MediaInfo {
        format: input.format().name().to_owned(),
        duration_us: u64::try_from(input.duration()).ok(),
        streams: input
            .streams()
            .map(|stream| MediaStream {
                index: stream.index() as u32,
                kind: format!("{:?}", stream.parameters().medium()).to_lowercase(),
                codec: stream.parameters().id().name().to_owned(),
            })
            .collect(),
    })
}

/// Repackage encoded packets without decoding or spawning ffmpeg. Run on an
/// IO dispatcher in Kotlin; this synchronous operation must not run on the UI thread.
#[uniffi::export]
pub fn remux_media(input_path: String, output_path: String) -> Result<(), MediaError> {
    initialize()?;
    let mut input = ffmpeg::format::input(&input_path).map_err(failed)?;
    let reservation = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)
        .map_err(failed)?;
    drop(reservation);
    let result = (|| {
        let mut output = ffmpeg::format::output(&output_path).map_err(failed)?;
        let mut mapping = Vec::new();
        let mut time_bases = Vec::new();
        let mut output_index = 0;
        for stream in input.streams() {
            time_bases.push(stream.time_base());
            if !matches!(
                stream.parameters().medium(),
                ffmpeg::media::Type::Audio | ffmpeg::media::Type::Video
            ) {
                mapping.push(None);
                continue;
            }
            mapping.push(Some(output_index));
            output_index += 1;
            let mut dest = output
                .add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))
                .map_err(failed)?;
            dest.set_parameters(stream.parameters());
            // FFmpeg requires an unset container-specific codec tag when remuxing.
            // dest owns these allocated parameters for the lifetime of output.
            unsafe {
                (*dest.parameters().as_mut_ptr()).codec_tag = 0;
            }
        }
        output.set_metadata(input.metadata().to_owned());
        output.write_header().map_err(failed)?;
        let mut packet = ffmpeg::Packet::empty();
        loop {
            match packet.read(&mut input) {
                Ok(()) => {}
                Err(ffmpeg::Error::Eof) => break,
                Err(error) => return Err(failed(error)),
            }
            let index = packet.stream();
            let Some(Some(dest)) = mapping.get(index) else {
                continue;
            };
            let stream = output
                .stream(*dest)
                .ok_or_else(|| failed("Missing output stream"))?;
            packet.rescale_ts(time_bases[index], stream.time_base());
            packet.set_position(-1);
            packet.set_stream(*dest);
            packet.write_interleaved(&mut output).map_err(failed)?;
        }
        output.write_trailer().map_err(failed)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(output_path);
    }
    result
}
