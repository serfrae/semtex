use thiserror::Error;

#[derive(Debug, Error)]
pub enum SemtexError {
    #[error("Unknown error")]
    Unknown,

    #[error("Couldn't open config: {0}")]
    OpenFileError(#[from] std::io::Error),

    #[error("Config deserialization error: {0}")]
    ConfigDeserializationError(#[from] toml::de::Error),

    #[error("Invalid callback data")]
    InvalidCallback,

    #[error("Request error: {0}")]
    RequestError(#[from] teloxide::RequestError),
}

pub type Result<T> = std::result::Result<T, SemtexError>;
