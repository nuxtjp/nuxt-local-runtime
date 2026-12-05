use crate::{AssetPlan, Error, MAX_MANIFEST_BYTES, Result, validation};
use serde::{Deserialize, de::IgnoredAny};
use std::{collections::BTreeMap, io::Read};

pub(crate) type Manifest = BTreeMap<String, Chunk>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Chunk {
    pub(crate) file: String,
    pub(crate) css: Option<Vec<String>>,
    pub(crate) assets: Option<Vec<String>>,
    pub(crate) is_entry: Option<bool>,
    pub(crate) imports: Option<Vec<String>>,
    pub(crate) dynamic_imports: Option<Vec<String>>,
    #[serde(rename = "src")]
    _src: Option<String>,
    #[serde(rename = "name")]
    _name: Option<String>,
    // Vite 8 still emits this legacy field.
    #[serde(rename = "names")]
    _names: Option<Vec<String>>,
    #[serde(rename = "isDynamicEntry")]
    _is_dynamic_entry: Option<bool>,
    #[serde(flatten)]
    unsupported: BTreeMap<String, IgnoredAny>,
}

pub struct ProductionAssets {
    pub(crate) manifest: Manifest,
}
impl ProductionAssets {
    /// Caller supplies a reviewed build-manifest stream; this library never
    /// opens arbitrary paths or performs network requests.
    pub fn read(mut reader: impl Read) -> Result<Self> {
        let mut bytes = Vec::new();
        reader
            .by_ref()
            .take((MAX_MANIFEST_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::InvalidManifest)?;
        Self::parse(&bytes)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(Error::Budget);
        }
        // Unknown interface fields require a reviewed adapter change, rather
        // than silently adopting unsupported Vite features such as import maps.
        let manifest: Manifest =
            serde_json::from_slice(bytes).map_err(|_| Error::InvalidManifest)?;
        if manifest.values().any(|chunk| !chunk.unsupported.is_empty()) {
            return Err(Error::Unsupported);
        }
        validation::validate(&manifest)?;
        Ok(Self { manifest })
    }
    pub fn entry(&self, name: &str) -> Result<AssetPlan> {
        AssetPlan::new(&self.manifest, name)
    }
    /// Raw output file names only. HTTP routing/decoding/filesystem containment
    /// remain the backend adapter's responsibility.
    pub fn files(&self) -> std::collections::BTreeSet<&str> {
        self.manifest
            .values()
            .flat_map(|chunk| {
                std::iter::once(chunk.file.as_str())
                    .chain(chunk.css.iter().flatten().map(String::as_str))
                    .chain(chunk.assets.iter().flatten().map(String::as_str))
            })
            .collect()
    }
}
