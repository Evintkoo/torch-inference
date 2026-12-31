// Copyright (c) 2026 Torviello.
//! What a person's model is added with. Everything of it is untrusted: the
//! shape is checked here, and the values by the engine, which registers the
//! model, loads it and runs it before Serve keeps it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The largest model file, and the engine is told the same.
pub const MODEL_BYTES: u64 = 1 << 30;
/// The most names one field may hold in bytes; the others are far shorter.
pub const FIELD_BYTES: usize = 256 * 1024;
/// The most names that are made up for a model that came without them.
const MOST_NUMBERED: u64 = 1024;
const NAME_CHARS: usize = 100;
const ID_CHARS: usize = 64;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preparation {
    pub resize_shorter: u32,
    pub resize_filter: String,
    pub image_mean: Vec<f64>,
    pub image_std: Vec<f64>,
    pub detector_output: Option<String>,
}

#[derive(Debug)]
pub struct Request {
    pub name: String,
    pub detection: bool,
    pub size: u32,
    pub preparation: Preparation,
    /// Empty when none were sent.
    pub labels: Vec<String>,
}

impl Request {
    /// The request in the form's text fields, each of which must be there.
    ///
    /// # Errors
    /// Why it is refused, in words for the person.
    pub fn read(fields: &BTreeMap<String, String>) -> Result<Self, String> {
        let field = |name: &str| {
            fields
                .get(name)
                .ok_or_else(|| format!("The form has no {name}."))
        };
        let name = field("name")?.trim();
        let leads_elsewhere = name.contains(['/', '\\']) || name.contains("..");
        if name.is_empty() || name.chars().count() > NAME_CHARS {
            return Err(format!("Give a name of 1 to {NAME_CHARS} characters."));
        }
        if leads_elsewhere || name.chars().any(char::is_control) {
            return Err("A name cannot hold /, \\, .. or control characters.".to_owned());
        }
        let detection = match field("task")?.as_str() {
            "classification" => false,
            "detection" => true,
            _ => return Err("The task is classification or detection.".to_owned()),
        };
        let size = field("size")?
            .parse()
            .map_err(|_| "The side of the picture is a whole number.".to_owned())?;
        let preparation = serde_json::from_str(field("preparation")?)
            .map_err(|_| "The preparation of the picture cannot be read.".to_owned())?;
        let mut labels: Vec<String> = field("labels")?.lines().map(str::to_owned).collect();
        while labels.last().is_some_and(String::is_empty) {
            labels.pop();
        }
        Ok(Self {
            name: name.to_owned(),
            detection,
            size,
            preparation,
            labels,
        })
    }

    /// Sets "Class 1" to "Class N" when no names were sent, and compares the
    /// number of names with what the model says it gives.
    ///
    /// # Errors
    /// A different number, or no names and no way to tell how many.
    pub fn name_answers(&mut self, answers: Option<u64>) -> Result<(), String> {
        let given = self.labels.len() as u64;
        match answers {
            Some(answers) if given == 0 && answers <= MOST_NUMBERED => {
                self.labels = (1..=answers).map(|n| format!("Class {n}")).collect();
                Ok(())
            }
            Some(answers) if given != 0 && given != answers => Err(format!(
                "The model gives {answers} kinds of answer, but {given} names were given."
            )),
            Some(answers) if given == 0 => Err(format!(
                "The model gives {answers} kinds of answer, more than the engine takes."
            )),
            None if given == 0 => Err(
                "The file does not say how many answers it gives. Add the names, one per line."
                    .to_owned(),
            ),
            _ => Ok(()),
        }
    }

    /// The engine's `ModelRegistration` of this model.
    #[must_use]
    pub fn registration(&self, id: &str, sha256: &str, import_file: &str) -> Value {
        let mut body = json!({
            "model_id": id,
            "display_name": self.name,
            "task": if self.detection { "detection" } else { "classification" },
            "format": "onnx",
            "asset_digest": {"algorithm": "sha256", "value": sha256},
            "labels": self.labels,
            "input_channels": 3,
            "input_height": self.size,
            "input_width": self.size,
            "resize_shorter": self.preparation.resize_shorter,
            "resize_filter": self.preparation.resize_filter,
            "image_mean": self.preparation.image_mean,
            "image_std": self.preparation.image_std,
            "import_file": import_file,
        });
        if let Some(output) = &self.preparation.detector_output {
            body["detector_output"] = json!(output);
        }
        body
    }
}

/// The id made from `name` that none of `taken` has, in any letter case.
#[must_use]
pub fn free_id(name: &str, taken: &BTreeSet<String>) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut id = words.join("-").to_ascii_lowercase();
    id.truncate(ID_CHARS);
    let id = match id.trim_end_matches('-') {
        "" => "model",
        id => id,
    };
    let taken: BTreeSet<String> = taken.iter().map(|one| one.to_ascii_lowercase()).collect();
    let mut free = id.to_owned();
    let mut number = 1_u32;
    // `import` is the engine's folder.
    while free == "import" || device_name(&free) || taken.contains(&free) {
        number += 1;
        free = format!("{id}-{number}");
    }
    free
}

/// Windows keeps these names for its devices; the engine refuses them.
fn device_name(id: &str) -> bool {
    let numbered = id
        .strip_prefix("com")
        .or_else(|| id.strip_prefix("lpt"))
        .is_some_and(|number| number.len() == 1 && number.bytes().all(|b| b.is_ascii_digit()));
    numbered || matches!(id, "con" | "prn" | "aux" | "nul")
}

/// Whether `id` is one [`free_id`] can have made.
#[must_use]
pub fn made_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
