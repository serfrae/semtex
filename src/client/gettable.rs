use {
    crate::{config::SolanaConfig, error::Result},
    std::{future::Future, pin::Pin},
};

/// Enables rpc workers to be generic over this trait
pub trait Gettable: Send + 'static {
    type Output;
    fn get(
        input: Self,
        config: &SolanaConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Self::Output>> + 'static + Send>>;
}
