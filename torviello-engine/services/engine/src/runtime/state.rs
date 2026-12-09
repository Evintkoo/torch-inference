// Copyright (c) 2026 Torviello.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    Unloaded,
    Queued,
    Loading,
    Ready,
    Draining,
    Failed,
}

impl LoadState {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unloaded => "unloaded",
            Self::Queued => "queued",
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Draining => "draining",
            Self::Failed => "failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoadState;

    #[test]
    fn every_state_has_its_wire_name_and_serializes_to_it() {
        let all = [
            (LoadState::Unloaded, "unloaded"),
            (LoadState::Queued, "queued"),
            (LoadState::Loading, "loading"),
            (LoadState::Ready, "ready"),
            (LoadState::Draining, "draining"),
            (LoadState::Failed, "failed"),
        ];
        for (state, name) in all {
            assert_eq!(state.as_str(), name);
            assert_eq!(
                serde_json::to_string(&state).expect("json"),
                format!("\"{name}\"")
            );
        }
    }
}
