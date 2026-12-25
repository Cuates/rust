use serde::{Serialize, Serializer};
use thiserror::Error;

#[derive(Debug, Error, Serialize)]
pub enum AppError {
    #[error("IO error: {0}")]
    Io(#[serde(serialize_with = "serialize_io_error")] std::io::Error),
    #[error("Sidecar error: {0}")]
    Sidecar(String),
    #[error("Pipeline aborted by user")]
    Aborted,
    #[error("FFprobe failure: {0}")]
    FfprobeFailed(String),
    #[error("Process error: {0}")]
    Process(String),
    #[error("Output error: {0}")]
    Output(#[from] OutputError),
}

/// Typed failures of the temp-then-rename output pipeline.
#[derive(Debug, Error)]
pub enum OutputError {
    #[error("Cannot create temporary folder {path}: {source}")]
    TempDirCreate {
        path: String,
        source: std::io::Error,
    },
    #[error("Destination {path} is locked or not writable: {source}")]
    DestinationLocked {
        path: String,
        source: std::io::Error,
    },
    #[error("Temporary file and destination are on different volumes: {path}")]
    CrossVolume { path: String },
    #[error("Output file is missing or empty: {path}")]
    EmptyOutput { path: String },
    #[error("Output verification failed: {check}")]
    VerificationFailed { check: VerifyCheck },
    #[error("Output file operation failed on {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
}

/// Which verification check rejected a finished output file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyCheck {
    Probe,
    VideoStream,
    Duration,
}

impl std::fmt::Display for VerifyCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            VerifyCheck::Probe => "ffprobe could not read the file",
            VerifyCheck::VideoStream => "no video stream found",
            VerifyCheck::Duration => "duration differs from the source",
        };
        f.write_str(text)
    }
}

impl Serialize for OutputError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

fn serialize_io_error<S>(error: &std::io::Error, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_serialization() {
        let err = AppError::Aborted;
        assert_eq!(serde_json::to_string(&err).unwrap(), "\"Aborted\"");

        let err2 = AppError::Sidecar("failed".to_string());
        assert_eq!(
            serde_json::to_string(&err2).unwrap(),
            "{\"Sidecar\":\"failed\"}"
        );

        let err3 = AppError::FfprobeFailed("broken".to_string());
        assert_eq!(
            serde_json::to_string(&err3).unwrap(),
            "{\"FfprobeFailed\":\"broken\"}"
        );

        let err4 = AppError::Process("err".to_string());
        assert_eq!(
            serde_json::to_string(&err4).unwrap(),
            "{\"Process\":\"err\"}"
        );

        let err5 = AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "not found",
        ));
        assert_eq!(
            serde_json::to_string(&err5).unwrap(),
            "{\"Io\":\"not found\"}"
        );
    }
}
