pub mod client;
pub mod config;
pub mod constants;
pub mod error;
pub mod pool;
pub mod processor;
pub mod positions;
pub mod protocols;
pub mod telegram;
pub mod transactions;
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
pub use transactions::*;
pub use types::*;
pub use worker::*;
pub use ws::*;
pub use positions::*;

pub fn get_discriminator(namespace: &str, name: &str) -> [u8; 8] {
    let preimage = format!("{}:{}", namespace, name);
    let mut sighash = [0u8; 8];
    sighash.copy_from_slice(
        &anchor_lang::solana_program::hash::hash(preimage.as_bytes()).to_bytes()[..8],
    );

    sighash
}
