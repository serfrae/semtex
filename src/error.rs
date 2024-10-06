use {solana_sdk::signature::Signature, thiserror::Error};

#[derive(Debug, Error)]
pub enum SemtexError {
    #[error("Unknown error")]
    Unknown,

    #[error("IO Error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Config deserialization error: {0}")]
    ConfigDeserializationError(#[from] toml::de::Error),

    #[error("Invalid callback data")]
    InvalidCallback,

    #[error("Request error: {0}")]
    RequestError(#[from] teloxide::RequestError),

    #[error("Failed to retrieve path")]
    NoPath,

    #[error("Invalid path: {0}")]
    InvalidPath(String),

    #[error("Pubsub client error: {0}")]
    PubsubClientError(#[from] solana_client::pubsub_client::PubsubClientError),

    #[error("Join error: {0}")]
    JoinError(#[from] tokio::task::JoinError),

    #[error("Invalid input string")]
    InvalidStr,

    #[error("Request timeout")]
    Timeout,

    #[error("Solana client error: {0}")]
    SolanaClientError(#[from] solana_client::client_error::ClientError),

    #[error("Solana program error: {0}")]
    SolanaProgramError(#[from] solana_program::program_error::ProgramError),

    #[error("Pubkey parse error: {0}")]
    PubkeyParseError(#[from] solana_sdk::pubkey::ParsePubkeyError),

    #[error("Not enough instructions")]
    NotEnoughInstructions(Signature),

    #[error("Program does not handle this type")]
    UnhandledType,

    #[error("Could not deserialize account details")]
    DeserializationError,

    #[error("Missing account")]
    MissingAccount,

    #[error("Unimplemented")]
    Unimplemented,

    #[error("Overflow")]
    Overflow,

    #[error("Token program error")]
    TokenProgramError,

    #[error("Instruction creation error")]
    InstructionCreationError,

    #[error("RwLock error")]
    RwLockError(String),

}

pub type Result<T> = std::result::Result<T, SemtexError>;
