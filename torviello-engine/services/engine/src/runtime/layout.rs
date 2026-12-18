// Copyright (c) 2026 Torviello.
//! Memory order of the classify input tensor (ticket 0065, C6).
use std::str::FromStr;

use serde::Deserialize;

/// The order the prepared image floats are written in. The tensor's logical
/// shape is always `[batch, channels, height, width]`; only the memory order
/// differs. `ChannelsLast` writes `[batch, height, width, channels]`, which a
/// model with channels-last weights reads without a transposing copy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputLayout {
    #[default]
    Nchw,
    ChannelsLast,
}

impl FromStr for InputLayout {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, ()> {
        match value {
            "nchw" => Ok(Self::Nchw),
            "channels_last" => Ok(Self::ChannelsLast),
            _ => Err(()),
        }
    }
}
