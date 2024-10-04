use {
    crate::error::Result,
    solana_sdk::signature::Signature,
    std::{future::Future, pin::Pin},
};

pub trait Sellable {
    type Output;
    fn execute_sell(
        &self,
        amount: u64,
    ) -> Pin<Box<dyn Future<Output = Result<Signature>> + Send + 'static>>;
}
