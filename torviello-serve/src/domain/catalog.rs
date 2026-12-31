// Copyright (c) 2026 Torviello.
//! The models Serve offers, as `catalog/catalog.toml` lists them. The file is
//! part of the program, so what is downloaded and checked is what was reviewed.

use serde::{Deserialize, Serialize};
use serde_json::json;

const CATALOG: &str = include_str!("../../catalog/catalog.toml");
const IMAGENET: &str = include_str!("../../catalog/labels/imagenet-1k.txt");
const COCO: &str = include_str!("../../catalog/labels/coco-80.txt");

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    #[serde(rename = "model")]
    pub models: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub task: String,
    pub description: String,
    pub recommended: bool,
    /// Whether this entry passed its check.
    #[serde(default)]
    pub passed: bool,
    /// Where on huggingface.co the files are.
    pub repository: String,
    pub revision: String,
    labels: Labels,
    pub licence: Licence,
    input: Input,
    pub files: Vec<File>,
    pub memory_bytes: Option<u64>,
    pub speed_ms: Option<f64>,
    pub measured_on: Option<String>,
}

#[derive(Debug, Deserialize)]
enum Labels {
    #[serde(rename = "imagenet-1k")]
    Imagenet,
    #[serde(rename = "coco-80")]
    Coco,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Licence {
    pub name: String,
    pub url: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    size: u32,
    #[serde(default)]
    resize_shorter: u32,
    resize_filter: String,
    resample: Option<String>,
    #[serde(default)]
    image_mean: Vec<f64>,
    #[serde(default)]
    image_std: Vec<f64>,
    detector_output: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub path: String,
    pub sha256: String,
    pub size_bytes: u64,
}

/// One model as the engine's registry file writes it.
#[derive(Serialize)]
struct Record<'a> {
    id: &'a str,
    display_name: &'a str,
    version: &'a str,
    task: &'a str,
    format: &'static str,
    size_bytes: u64,
    content_hash: String,
    source_url: String,
    license: &'a str,
    description: &'a str,
    labels: Vec<&'static str>,
    input_channels: u32,
    input_height: u32,
    input_width: u32,
    resize_shorter: u32,
    resize_filter: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    resample: Option<&'a str>,
    image_mean: &'a [f64],
    image_std: &'a [f64],
    #[serde(skip_serializing_if = "Option::is_none")]
    detector_output: Option<&'a str>,
}

#[derive(Serialize)]
struct Registry<'a> {
    models: Vec<Record<'a>>,
}

impl Entry {
    fn url(&self, file: &File) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repository, self.revision, file.path
        )
    }
}

impl Catalog {
    /// The entries of the built-in catalog that passed their check.
    ///
    /// # Errors
    /// As [`Self::parse`].
    pub fn load() -> Result<Self, String> {
        Self::parse(CATALOG).map(Self::offered)
    }

    /// Every entry of a catalog file, offered or not.
    ///
    /// # Errors
    /// When the file is not a catalog, or an entry has other than one file,
    /// which is what the engine can hold.
    pub fn parse(text: &str) -> Result<Self, String> {
        let catalog: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        match catalog.models.iter().find(|model| model.files.len() != 1) {
            None => Ok(catalog),
            Some(model) => Err(format!("{} must have one file", model.id)),
        }
    }

    /// The entries the program offers.
    #[must_use]
    pub fn offered(mut self) -> Self {
        self.models.retain(|model| model.passed);
        self
    }

    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.models.iter().find(|model| model.id == id)
    }

    /// The registry file the engine reads.
    ///
    /// # Panics
    /// Not in practice: every value is a string or a number.
    #[must_use]
    pub fn engine_registry(&self) -> String {
        let models = self.models.iter().map(|model| {
            let file = &model.files[0];
            let labels = match model.labels {
                Labels::Imagenet => IMAGENET,
                Labels::Coco => COCO,
            };
            Record {
                id: &model.id,
                display_name: &model.name,
                version: &model.revision,
                task: &model.task,
                format: "onnx",
                size_bytes: file.size_bytes,
                content_hash: format!("sha256:{}", file.sha256),
                source_url: model.url(file),
                license: &model.licence.name,
                description: &model.description,
                labels: labels.lines().collect(),
                input_channels: 3,
                input_height: model.input.size,
                input_width: model.input.size,
                resize_shorter: model.input.resize_shorter,
                resize_filter: &model.input.resize_filter,
                resample: model.input.resample.as_deref(),
                image_mean: &model.input.image_mean,
                image_std: &model.input.image_std,
                detector_output: model.input.detector_output.as_deref(),
            }
        });
        let registry = Registry {
            models: models.collect(),
        };
        toml::to_string(&registry).expect("strings and numbers are TOML")
    }

    /// The body of the engine's download call for `id`, if it is in the catalog.
    #[must_use]
    pub fn download(&self, id: &str) -> Option<String> {
        let model = self.find(id)?;
        let file = &model.files[0];
        Some(
            json!({
                "source": {"scheme": "https", "url": model.url(file)},
                "expected_digest": {"algorithm": "sha256", "value": file.sha256},
            })
            .to_string(),
        )
    }
}
