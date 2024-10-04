use {
    crate::{config::ClientConfig, error::Result},
    std::{future::Future, pin::Pin},
};

pub trait Sellable: Send + Sync + 'static {
    type Output;
    fn execute_sell(self, config: ClientConfig) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>>;
}
