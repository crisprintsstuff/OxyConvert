//! Packing, unpacking, reading, and writing `.oxyaddon` archives.

use crate::converters::wasm::PluginRuntime;
use crate::package::manifest::AddonManifest;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

pub const ADDON_EXTENSION: &str = "oxyaddon";
pub const MANIFEST_FILENAME: &str = "manifest.json";
pub const PLUGIN_JSON_FILENAME: &str = "plugin.json";
pub const DEFAULT_ENTRY_POINT: &str = "main.py";

#[derive(Debug)]
pub enum BundleError {
    Io(io::Error),
    Zip(zip::result::ZipError),
    Json(serde_json::Error),
    MissingManifest,
    MissingEntryPoint(String),
    InvalidPath(String),
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Zip(e) => write!(f, "Zip error: {e}"),
            Self::Json(e) => write!(f, "JSON error: {e}"),
            Self::MissingManifest => {
                write!(f, "Manifest file 'manifest.json' is missing from package")
            }
            Self::MissingEntryPoint(ep) => write!(
                f,
                "Entry point '{ep}' specified in manifest was not found in package"
            ),
            Self::InvalidPath(p) => write!(f, "Invalid package path: {p}"),
        }
    }
}

impl std::error::Error for BundleError {}

impl From<io::Error> for BundleError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<zip::result::ZipError> for BundleError {
    fn from(e: zip::result::ZipError) -> Self {
        Self::Zip(e)
    }
}

impl From<serde_json::Error> for BundleError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// In-memory representation of an `.oxyaddon` package.
#[derive(Debug, Clone)]
pub struct AddonPackage {
    pub manifest: AddonManifest,
    pub main_script: String,
    pub wat_script: Option<String>,
    pub icon_png: Option<Vec<u8>>,
    pub extra_files: BTreeMap<String, Vec<u8>>,
}

impl AddonPackage {
    /// Create a new package from manifest and main python script.
    pub fn new(manifest: AddonManifest, main_script: impl Into<String>) -> Self {
        Self {
            manifest,
            main_script: main_script.into(),
            wat_script: None,
            icon_png: None,
            extra_files: BTreeMap::new(),
        }
    }

    pub fn runtime(&self) -> PluginRuntime {
        let declared = self
            .extra_files
            .get(PLUGIN_JSON_FILENAME)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(|text| oxy_plugin::addon::manifest_kind(text).ok());
        if let Some((kind, _)) = declared {
            return match kind {
                oxy_plugin::addon::AddonKind::Python => PluginRuntime::Python,
                oxy_plugin::addon::AddonKind::Wasm => PluginRuntime::Wasm,
            };
        }
        if self.wat_script.is_some() || self.extra_files.contains_key("plugin.wasm") {
            PluginRuntime::Wasm
        } else {
            PluginRuntime::Python
        }
    }

    /// Check the exact archive with the same loader used by OxyBrush.
    pub(crate) fn validated_archive(
        &self,
    ) -> Result<(Vec<u8>, oxy_plugin::addon::AddonInfo), String> {
        let bytes = self.to_bytes().map_err(|error| error.to_string())?;
        let (info, files) = oxy_plugin::addon::inspect(&bytes)?;
        let mut paths = BTreeSet::new();
        for (path, _) in files {
            // The destination might use a case-insensitive filesystem. Compare
            // normalized relative paths so an entry cannot overwrite metadata.
            let normalized: PathBuf = Path::new(&path.to_lowercase())
                .components()
                .filter_map(|component| match component {
                    Component::Normal(name) => Some(name),
                    _ => None,
                })
                .collect();
            if normalized.as_os_str().is_empty() || !paths.insert(normalized) {
                return Err(format!("Conflicting file path in add-on: {path}"));
            }
        }
        for path in &paths {
            if path
                .ancestors()
                .skip(1)
                .any(|parent| paths.contains(parent))
            {
                return Err(format!(
                    "An add-on file is used as a folder: {}",
                    path.display()
                ));
            }
        }
        Ok((bytes, info))
    }

    /// Read an `.oxyaddon` from a file path (either a `.oxyaddon` zip file or an unpacked directory).
    pub fn open(path: impl AsRef<Path>) -> Result<Self, BundleError> {
        let p = path.as_ref();
        if p.is_dir() {
            Self::from_directory(p)
        } else if p.is_file() {
            Self::from_archive_file(p)
        } else {
            Err(BundleError::InvalidPath(p.display().to_string()))
        }
    }

    /// Read package from a ZIP archive file.
    pub fn from_archive_file(path: &Path) -> Result<Self, BundleError> {
        let file = File::open(path)?;
        Self::from_reader(file)
    }

    /// Read package from any reader containing ZIP bytes.
    pub fn from_reader<R: Read + io::Seek>(reader: R) -> Result<Self, BundleError> {
        let mut zip = ZipArchive::new(reader)?;
        let mut manifest_bytes = None;
        let mut files = BTreeMap::new();

        for i in 0..zip.len() {
            let mut file = zip.by_index(i)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().to_string();
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;

            if name == MANIFEST_FILENAME {
                manifest_bytes = Some(buf);
            } else {
                files.insert(name, buf);
            }
        }

        let native = files.get(PLUGIN_JSON_FILENAME);
        let kind = native
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(|text| oxy_plugin::addon::manifest_kind(text).ok());
        let is_wasm = match &kind {
            Some((kind, _)) => *kind == oxy_plugin::addon::AddonKind::Wasm,
            None => files.contains_key("plugin.wat") || files.contains_key("plugin.wasm"),
        };
        let manifest = if let Some(bytes) = manifest_bytes {
            serde_json::from_slice(&bytes)?
        } else {
            let fields: serde_json::Value =
                serde_json::from_slice(native.ok_or(BundleError::MissingManifest)?)?;
            let mut manifest = AddonManifest::default();
            for (key, value) in [
                ("name", &mut manifest.name),
                ("version", &mut manifest.version),
                ("author", &mut manifest.author),
                ("description", &mut manifest.description),
            ] {
                if let Some(text) = fields[key].as_str() {
                    *value = text.to_owned();
                }
            }
            manifest.id = fields["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .unwrap_or(&manifest.name)
                .to_owned();
            if let Some((_, Some(entry))) = kind {
                manifest.entry_point = entry;
            }
            manifest
        };
        let script_bytes = files
            .remove(&manifest.entry_point)
            .or_else(|| is_wasm.then(Vec::new))
            .ok_or_else(|| BundleError::MissingEntryPoint(manifest.entry_point.clone()))?;
        let main_script = String::from_utf8(script_bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

        let wat_bytes = files.remove("plugin.wat");
        let wat_script = wat_bytes.and_then(|b| String::from_utf8(b).ok());

        let icon_png = files.remove("icon.png");

        Ok(Self {
            manifest,
            main_script,
            wat_script,
            icon_png,
            extra_files: files,
        })
    }

    /// Read package from an uncompressed directory.
    pub fn from_directory(dir: &Path) -> Result<Self, BundleError> {
        let manifest_path = dir.join(MANIFEST_FILENAME);
        if !manifest_path.is_file() {
            return Err(BundleError::MissingManifest);
        }
        let manifest_content = fs::read_to_string(&manifest_path)?;
        let manifest: AddonManifest = serde_json::from_str(&manifest_content)?;

        let entry_path = dir.join(&manifest.entry_point);
        let main_script = if entry_path.is_file() {
            fs::read_to_string(&entry_path)?
        } else if dir.join("plugin.wat").is_file() || dir.join("plugin.wasm").is_file() {
            String::new()
        } else {
            return Err(BundleError::MissingEntryPoint(manifest.entry_point.clone()));
        };

        let icon_path = dir.join("icon.png");
        let icon_png = if icon_path.is_file() {
            fs::read(&icon_path).ok()
        } else {
            None
        };

        let mut extra_files = BTreeMap::new();
        scan_directory_files(
            dir,
            dir,
            &mut extra_files,
            &[MANIFEST_FILENAME, &manifest.entry_point, "icon.png"],
        )?;

        let wat_script = if dir.join("plugin.wat").is_file() {
            fs::read_to_string(dir.join("plugin.wat")).ok()
        } else {
            None
        };

        Ok(Self {
            manifest,
            main_script,
            wat_script,
            icon_png,
            extra_files,
        })
    }

    /// Pack the addon into a `.oxyaddon` ZIP archive file.
    pub fn save_to_archive(&self, out_path: impl AsRef<Path>) -> Result<(), BundleError> {
        let path = out_path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(path)?;
        self.write_zip(file)?;
        Ok(())
    }

    /// Pack into an in-memory byte buffer.
    pub fn to_bytes(&self) -> Result<Vec<u8>, BundleError> {
        let mut cursor = Cursor::new(Vec::new());
        self.write_zip(&mut cursor)?;
        Ok(cursor.into_inner())
    }

    /// Write ZIP to a writable stream.
    pub fn write_zip<W: Write + io::Seek>(&self, writer: W) -> Result<(), BundleError> {
        let mut zip = ZipWriter::new(writer);
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);

        // 1. Write plugin.json (native OxyBrush manifest)
        zip.start_file(PLUGIN_JSON_FILENAME, options)?;
        zip.write_all(&self.native_manifest()?)?;

        // 1b. Write manifest.json (extended OxyConvert manifest)
        zip.start_file(MANIFEST_FILENAME, options)?;
        let manifest_json = serde_json::to_string_pretty(&self.manifest)?;
        zip.write_all(manifest_json.as_bytes())?;

        // 2. Write WebAssembly plugin.wat if present
        if let Some(wat) = &self.wat_script {
            zip.start_file("plugin.wat", options)?;
            zip.write_all(wat.as_bytes())?;
        }

        // 2b. Write main python script
        if self.runtime() == PluginRuntime::Python || !self.main_script.is_empty() {
            zip.start_file(&self.manifest.entry_point, options)?;
            zip.write_all(self.main_script.as_bytes())?;
        }

        // 3. Write optional icon
        if let Some(icon) = &self.icon_png {
            zip.start_file("icon.png", options)?;
            zip.write_all(icon)?;
        }

        // 4. Write any extra files
        for (rel_path, content) in self.companion_files() {
            zip.start_file(rel_path, options)?;
            zip.write_all(content)?;
        }

        zip.finish()?;
        Ok(())
    }

    /// Unpack to an output directory on disk.
    pub fn unpack_to_directory(&self, dest: impl AsRef<Path>) -> Result<(), BundleError> {
        let d = dest.as_ref();
        fs::create_dir_all(d)?;

        // plugin.json (native OxyBrush manifest)
        fs::write(d.join(PLUGIN_JSON_FILENAME), self.native_manifest()?)?;

        // manifest.json
        let manifest_json = serde_json::to_string_pretty(&self.manifest)?;
        fs::write(d.join(MANIFEST_FILENAME), manifest_json)?;

        // WebAssembly plugin.wat if present
        if let Some(wat) = &self.wat_script {
            fs::write(d.join("plugin.wat"), wat)?;
        }

        // main script
        if self.runtime() == PluginRuntime::Python || !self.main_script.is_empty() {
            let script_path = d.join(&self.manifest.entry_point);
            if let Some(parent) = script_path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(script_path, &self.main_script)?;
        }

        // icon
        if let Some(icon) = &self.icon_png {
            fs::write(d.join("icon.png"), icon)?;
        }

        // extra files
        for (rel, bytes) in self.companion_files() {
            let out_file = d.join(rel);
            if let Some(p) = out_file.parent() {
                fs::create_dir_all(p)?;
            }
            fs::write(out_file, bytes)?;
        }

        Ok(())
    }

    fn native_manifest(&self) -> Result<Vec<u8>, BundleError> {
        if let Some(bytes) = self.extra_files.get(PLUGIN_JSON_FILENAME) {
            let mut fields: serde_json::Map<String, serde_json::Value> =
                serde_json::from_slice(bytes)?;
            fields.insert("id".into(), self.manifest.safe_stem().into());
            fields.insert("name".into(), self.manifest.name.clone().into());
            fields.insert("version".into(), self.manifest.version.clone().into());
            fields.insert(
                "description".into(),
                self.manifest.description.clone().into(),
            );
            if fields.get("kind").and_then(serde_json::Value::as_str) == Some("python") {
                fields.insert("entry".into(), self.manifest.entry_point.clone().into());
                fields.insert("author".into(), self.manifest.author.clone().into());
                fields.insert(
                    "category".into(),
                    self.manifest.category.display_name().into(),
                );
            }
            return Ok(serde_json::to_vec_pretty(&fields)?);
        }

        if self.runtime() == PluginRuntime::Wasm {
            return Ok(serde_json::to_vec_pretty(&serde_json::json!({
                "id": self.manifest.safe_stem(),
                "name": self.manifest.name,
                "version": self.manifest.version,
                "description": self.manifest.description,
                "kind": "wasm",
                "api": 1,
                "commands": [{"id": "apply", "label": "Apply"}],
            }))?);
        }
        Ok(self.manifest.to_plugin_json().into_bytes())
    }

    fn companion_files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.extra_files.iter().filter_map(|(path, bytes)| {
            let path = path.as_str();
            let written_separately = matches!(path, MANIFEST_FILENAME | PLUGIN_JSON_FILENAME)
                || path == self.manifest.entry_point
                || (path == "plugin.wat" && self.wat_script.is_some())
                || (path == "icon.png" && self.icon_png.is_some());
            (!written_separately).then_some((path, bytes.as_slice()))
        })
    }
}

fn scan_directory_files(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
    ignore: &[&str],
) -> io::Result<()> {
    if !current.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let p = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            scan_directory_files(root, &p, out, ignore)?;
        } else if p.is_file()
            && let Ok(rel) = p.strip_prefix(root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !ignore.iter().any(|&ig| rel_str == ig) {
                let bytes = fs::read(&p)?;
                out.insert(rel_str, bytes);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_check_rejects_entry_paths_that_conflict_with_manifest() {
        for entry in ["./plugin.json", "Plugin.JSON", "plugin.json/main.py"] {
            let manifest = AddonManifest {
                entry_point: entry.into(),
                ..Default::default()
            };
            let package = AddonPackage::new(manifest, "print('hello')");
            assert!(
                package.validated_archive().is_err(),
                "{entry} passed validation"
            );
        }
    }

    #[test]
    fn test_package_roundtrip() {
        let manifest = AddonManifest {
            id: "com.test.addon".into(),
            name: "Test Addon".into(),
            version: "1.2.0".into(),
            author: "Tester".into(),
            description: "Testing roundtrip".into(),
            ..Default::default()
        };
        let script = "import oxybrush\nprint('hello world')\n";
        let package = AddonPackage::new(manifest.clone(), script);

        let zip_bytes = package.to_bytes().expect("pack should succeed");
        let unpacked =
            AddonPackage::from_reader(Cursor::new(zip_bytes)).expect("unpack should succeed");

        assert_eq!(unpacked.manifest.id, "com.test.addon");
        assert_eq!(unpacked.manifest.name, "Test Addon");
        assert_eq!(unpacked.main_script, script);
    }
}
