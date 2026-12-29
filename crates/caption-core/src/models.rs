//! Model manifest, installation, verification, and downloads.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_PACK: &str = "en-es-it-pt";
pub const VAD_ID: &str = "vad";
const MANIFEST_JSON: &str = include_str!("../assets/model_manifest.json");
const MAX_UNCOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("model store: {0}")]
    Io(#[from] std::io::Error),
    #[error("unknown model pack: {0}")]
    UnknownPack(String),
    #[error("the model pack {0} is not installed")]
    NotInstalled(String),
    #[error("model download failed: {0}")]
    Download(String),
    #[error("checksum mismatch for {file}: expected {expected}, got {actual}")]
    HashMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    #[error("uncompressed model is larger than the allowed limit")]
    TooLarge,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelPack {
    pub id: String,
    pub languages: Vec<String>,
    pub file_name: String,
    pub compressed_size: u64,
    pub sha256: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SharedAsset {
    pub id: String,
    pub file_name: String,
    pub installed_name: String,
    pub compressed_size: u64,
    pub sha256: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelManifest {
    pub repository: String,
    pub revision: String,
    pub packs: Vec<ModelPack>,
    pub shared: Vec<SharedAsset>,
}

pub fn manifest() -> &'static ModelManifest {
    static MANIFEST: OnceLock<ModelManifest> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        serde_json::from_str(MANIFEST_JSON).expect("embedded model manifest must be valid")
    })
}

pub fn pack(pack_id: &str) -> Option<&'static ModelPack> {
    manifest().packs.iter().find(|pack| pack.id == pack_id)
}

pub fn vad_asset() -> &'static SharedAsset {
    manifest()
        .shared
        .iter()
        .find(|asset| asset.id == VAD_ID)
        .expect("embedded model manifest must contain the VAD asset")
}

pub fn pack_for_language(language: &str) -> Option<&'static ModelPack> {
    manifest()
        .packs
        .iter()
        .find(|pack| pack.languages.iter().any(|code| code == language))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelPaths {
    pub pack_id: String,
    pub asr: PathBuf,
    pub vad: PathBuf,
    pub languages: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadProgress {
    pub pack_id: String,
    pub file_name: String,
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Clone, Debug)]
pub struct ModelStore {
    data_dir: PathBuf,
    bundled_dirs: Vec<PathBuf>,
}

impl ModelStore {
    pub fn new(data_dir: PathBuf, bundled_dirs: Vec<PathBuf>) -> Result<Self, ModelError> {
        fs::create_dir_all(&data_dir)?;
        Ok(Self {
            data_dir,
            bundled_dirs,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn asr_path(&self, pack_id: &str) -> PathBuf {
        self.data_dir.join(format!("{pack_id}.tzf"))
    }

    pub fn vad_path(&self) -> PathBuf {
        self.data_dir.join(vad_asset().installed_name.as_str())
    }

    pub fn is_installed(&self, pack_id: &str) -> bool {
        pack(pack_id).is_some() && self.asr_path(pack_id).is_file() && self.vad_path().is_file()
    }

    pub fn installed_packs(&self) -> Vec<&'static ModelPack> {
        manifest()
            .packs
            .iter()
            .filter(|pack| self.is_installed(&pack.id))
            .collect()
    }

    pub fn installed_bytes(&self) -> u64 {
        let mut bytes = 0;
        for pack in self.installed_packs() {
            if let Ok(metadata) = fs::metadata(self.asr_path(&pack.id)) {
                bytes += metadata.len();
            }
        }
        if let Ok(metadata) = fs::metadata(self.vad_path()) {
            bytes += metadata.len();
        }
        bytes
    }

    pub fn model_paths(&self, pack_id: &str) -> Option<ModelPaths> {
        let pack = pack(pack_id)?;
        let asr = self.asr_path(pack_id);
        let vad = self.vad_path();
        if asr.is_file() && vad.is_file() {
            Some(ModelPaths {
                pack_id: pack.id.clone(),
                asr,
                vad,
                languages: pack.languages.clone(),
            })
        } else {
            None
        }
    }

    /// Install from the bundled copies when present. This is offline-safe and
    /// is called at startup for the default pack.
    pub fn ensure_installed(&self, pack_id: &str) -> Result<ModelPaths, ModelError> {
        self.ensure_vad_from_bundle()?;
        let pack = pack(pack_id).ok_or_else(|| ModelError::UnknownPack(pack_id.into()))?;
        let destination = self.asr_path(pack_id);
        if !destination.is_file() {
            let bundled = self
                .find_bundled(&pack.file_name)
                .ok_or_else(|| ModelError::NotInstalled(pack_id.into()))?;
            install_gzip(&bundled, &destination, &pack.sha256, pack.compressed_size)?;
        }
        self.model_paths(pack_id)
            .ok_or_else(|| ModelError::NotInstalled(pack_id.into()))
    }

    fn ensure_vad_from_bundle(&self) -> Result<(), ModelError> {
        if self.vad_path().is_file() {
            return Ok(());
        }
        let asset = vad_asset();
        let bundled = self
            .find_bundled(&asset.file_name)
            .ok_or_else(|| ModelError::NotInstalled("silero_vad.onnx".into()))?;
        install_gzip(
            &bundled,
            &self.vad_path(),
            &asset.sha256,
            asset.compressed_size,
        )
    }

    fn find_bundled(&self, file_name: &str) -> Option<PathBuf> {
        for directory in &self.bundled_dirs {
            let candidate = directory.join(file_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            let nested = directory.join("models").join(file_name);
            if nested.is_file() {
                return Some(nested);
            }
        }
        None
    }

    /// Download and install a pack (and the shared VAD if needed). The callback
    /// receives throttled progress updates.
    pub fn download_pack(
        &self,
        pack_id: &str,
        mut progress: impl FnMut(DownloadProgress),
    ) -> Result<ModelPaths, ModelError> {
        let pack = pack(pack_id).ok_or_else(|| ModelError::UnknownPack(pack_id.into()))?;
        self.ensure_vad_download(&mut progress)?;

        let destination = self.asr_path(pack_id);
        if !destination.is_file() {
            if let Some(bundled) = self.find_bundled(&pack.file_name) {
                install_gzip(&bundled, &destination, &pack.sha256, pack.compressed_size)?;
            } else {
                let part = self.data_dir.join(format!("{}.part", pack.file_name));
                download_to_part(
                    &pack.url,
                    &part,
                    &pack.sha256,
                    pack.compressed_size,
                    &pack.id,
                    &pack.file_name,
                    &mut progress,
                )?;
                install_gzip(&part, &destination, &pack.sha256, pack.compressed_size)?;
                let _ = fs::remove_file(&part);
            }
        }
        self.model_paths(pack_id)
            .ok_or_else(|| ModelError::NotInstalled(pack_id.into()))
    }

    fn ensure_vad_download(
        &self,
        progress: &mut impl FnMut(DownloadProgress),
    ) -> Result<(), ModelError> {
        if self.vad_path().is_file() {
            return Ok(());
        }
        let asset = vad_asset();
        if let Some(bundled) = self.find_bundled(&asset.file_name) {
            return install_gzip(
                &bundled,
                &self.vad_path(),
                &asset.sha256,
                asset.compressed_size,
            );
        }
        let part = self.data_dir.join(format!("{}.part", asset.file_name));
        download_to_part(
            &asset.url,
            &part,
            &asset.sha256,
            asset.compressed_size,
            "shared",
            &asset.file_name,
            progress,
        )?;
        install_gzip(
            &part,
            &self.vad_path(),
            &asset.sha256,
            asset.compressed_size,
        )?;
        let _ = fs::remove_file(&part);
        Ok(())
    }

    pub fn remove_pack(&self, pack_id: &str) -> Result<(), ModelError> {
        let path = self.asr_path(pack_id);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

fn sha256_file(path: &Path) -> Result<String, ModelError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

fn verify_file(path: &Path, expected_sha: &str, expected_size: u64) -> Result<(), ModelError> {
    let metadata = fs::metadata(path)?;
    if metadata.len() != expected_size {
        return Err(ModelError::HashMismatch {
            file: path.display().to_string(),
            expected: format!("{expected_sha} ({expected_size} bytes)"),
            actual: format!("{} bytes", metadata.len()),
        });
    }
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(expected_sha) {
        return Err(ModelError::HashMismatch {
            file: path.display().to_string(),
            expected: expected_sha.to_string(),
            actual,
        });
    }
    Ok(())
}

fn install_gzip(
    source: &Path,
    destination: &Path,
    expected_sha: &str,
    expected_size: u64,
) -> Result<(), ModelError> {
    verify_file(source, expected_sha, expected_size)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = destination.with_extension("tmp");
    let input = File::open(source)?;
    let decoder = GzDecoder::new(input);
    let mut limited = decoder.take(MAX_UNCOMPRESSED_BYTES + 1);
    {
        let mut output = File::create(&temporary)?;
        let written = std::io::copy(&mut limited, &mut output)?;
        if written > MAX_UNCOMPRESSED_BYTES {
            let _ = fs::remove_file(&temporary);
            return Err(ModelError::TooLarge);
        }
        output.sync_all()?;
    }
    fs::rename(&temporary, destination)?;
    Ok(())
}

fn download_to_part(
    url: &str,
    part: &Path,
    expected_sha: &str,
    expected_size: u64,
    pack_id: &str,
    file_name: &str,
    progress: &mut impl FnMut(DownloadProgress),
) -> Result<(), ModelError> {
    if part.is_file() {
        let existing = fs::metadata(part).map(|meta| meta.len()).unwrap_or(0);
        if existing > expected_size {
            let _ = fs::remove_file(part);
        } else if existing == expected_size {
            if verify_file(part, expected_sha, expected_size).is_ok() {
                progress(DownloadProgress {
                    pack_id: pack_id.to_string(),
                    file_name: file_name.to_string(),
                    downloaded: expected_size,
                    total: expected_size,
                });
                return Ok(());
            }
            let _ = fs::remove_file(part);
        }
    }

    let existing = if part.is_file() {
        fs::metadata(part).map(|meta| meta.len()).unwrap_or(0)
    } else {
        0
    };
    let client = reqwest::blocking::Client::builder()
        .user_agent("Captionr/0.1 (+https://github.com/shersdk/captionr)")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(30 * 60))
        .build()
        .map_err(|error| ModelError::Download(error.to_string()))?;
    let mut request = client.get(url);
    if existing > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={existing}-"));
    }
    let mut response = request
        .send()
        .map_err(|error| ModelError::Download(error.to_string()))?;
    let status = response.status();
    let append = if status == reqwest::StatusCode::PARTIAL_CONTENT {
        true
    } else if status.is_success() {
        false
    } else if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing == expected_size {
        if verify_file(part, expected_sha, expected_size).is_ok() {
            progress(DownloadProgress {
                pack_id: pack_id.to_string(),
                file_name: file_name.to_string(),
                downloaded: expected_size,
                total: expected_size,
            });
            return Ok(());
        }
        return Err(ModelError::Download("resume request rejected".into()));
    } else {
        return Err(ModelError::Download(format!(
            "server returned {status} for {url}"
        )));
    };

    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(part)?;
    let mut downloaded = if append { existing } else { 0 };
    let mut last_report = downloaded;
    let report_every = (expected_size / 100).max(256 * 1024);
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let count = response
            .read(&mut buffer)
            .map_err(|error| ModelError::Download(error.to_string()))?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        downloaded += count as u64;
        if downloaded - last_report >= report_every || downloaded >= expected_size {
            last_report = downloaded;
            progress(DownloadProgress {
                pack_id: pack_id.to_string(),
                file_name: file_name.to_string(),
                downloaded,
                total: expected_size.max(downloaded),
            });
        }
    }
    file.sync_all()?;
    drop(file);
    progress(DownloadProgress {
        pack_id: pack_id.to_string(),
        file_name: file_name.to_string(),
        downloaded,
        total: expected_size.max(downloaded),
    });
    if downloaded != expected_size {
        return Err(ModelError::Download(format!(
            "download incomplete: {downloaded} of {expected_size} bytes"
        )));
    }
    verify_file(part, expected_sha, expected_size)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    #[test]
    fn manifest_has_all_packs_and_default_languages() {
        let manifest = manifest();
        assert_eq!(manifest.packs.len(), 38);
        assert_eq!(vad_asset().file_name, "silero_vad.onnx.gz");
        let english = pack(DEFAULT_PACK).unwrap();
        assert!(english.languages.contains(&"en".to_string()));
        let russian = pack_for_language("ru").unwrap();
        assert_eq!(russian.id, "en-ru-uk");
        assert!(pack("missing").is_none());
    }

    #[test]
    fn verifies_gzip_and_installs_atomically() {
        let temp = tempfile::tempdir().unwrap();
        let gz_path = temp.path().join("fixture.tzf.gz");
        let contents = b"test model bytes";
        {
            let file = File::create(&gz_path).unwrap();
            let mut encoder = GzEncoder::new(file, Compression::default());
            encoder.write_all(contents).unwrap();
            encoder.finish().unwrap();
        }
        let sha = sha256_file(&gz_path).unwrap();
        let size = fs::metadata(&gz_path).unwrap().len();
        let destination = temp.path().join("fixture.tzf");
        install_gzip(&gz_path, &destination, &sha, size).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), contents);
        assert!(!destination.with_extension("tmp").exists());
    }

    #[test]
    fn rejects_wrong_checksum() {
        let temp = tempfile::tempdir().unwrap();
        let gz_path = temp.path().join("fixture.tzf.gz");
        let file = File::create(&gz_path).unwrap();
        let mut encoder = GzEncoder::new(file, Compression::default());
        encoder.write_all(b"fixture").unwrap();
        encoder.finish().unwrap();
        let size = fs::metadata(&gz_path).unwrap().len();
        let error = install_gzip(
            &gz_path,
            &temp.path().join("out.tzf"),
            "0000000000000000000000000000000000000000000000000000000000000000",
            size,
        )
        .unwrap_err();
        assert!(matches!(error, ModelError::HashMismatch { .. }));
    }

    #[test]
    fn installs_bundled_pack() {
        // A synthetic store whose data dir is empty but whose bundled dir has
        // the real manifest's English pack would require network-sized files.
        // This test exercises the offline path only when the developer has the
        // workspace models directory present.
        let Some(workspace_models) = std::env::var("CAPTIONR_TEST_MODELS").ok() else {
            return;
        };
        let temp = tempfile::tempdir().unwrap();
        let store = ModelStore::new(
            temp.path().to_path_buf(),
            vec![PathBuf::from(workspace_models)],
        )
        .unwrap();
        let paths = store.ensure_installed(DEFAULT_PACK).unwrap();
        assert!(paths.asr.is_file());
        assert!(paths.vad.is_file());
    }
}
