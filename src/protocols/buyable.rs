use {
    crate::{error::Result, config::ClientConfig},
    solana_sdk::signature::Signature,
    std::{future::Future, pin::Pin},
};

pub trait Buyable {
    type Output;
    fn execute_buy(self, config: ClientConfig) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>>;
}
