use {
    crate::{config::ClientConfig, error::Result},
    solana_sdk::signature::Signature,
    std::{future::Future, pin::Pin},
};

pub trait Sellable {
    type Output;
    fn execute_sell(self, config: ClientConfig) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>>;
}
