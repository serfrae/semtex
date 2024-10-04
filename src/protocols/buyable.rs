use {
    crate::error::Result,
    solana_sdk::signature::Signature,
    std::{future::Future, pin::Pin},
};

pub trait Buyable {
    type Output;
    fn execute_buy(
        &self,
        amount: u64,
    ) -> Pin<Box<dyn Future<Output = Result<Signature>> + Send + 'static>>;
}
