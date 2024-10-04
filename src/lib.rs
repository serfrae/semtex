pub mod client;
pub mod config;
pub mod constants;
pub mod error;
pub mod pool;
pub mod processor;
pub mod protocols;
pub mod telegram;
pub mod types;
pub mod worker;
pub mod ws;

pub use client::*;
pub use constants::*;
pub use error::*;
pub use pool::*;
pub use processor::*;
pub use protocols::*;
pub use telegram::*;
pub use types::*;
pub use worker::*;
pub use ws::*;

pub fn get_discriminator(name: &str) -> [u8; 8] {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();

    hasher.update(name);
    let result = hasher.finalize();
    let mut discriminator = [0u8; 8];
    discriminator.copy_from_slice(&result[..8]);

    discriminator
}
