use {
    crate::{config::ClientConfig, error::Result},
    solana_sdk::instruction::Instruction,
    std::{future::Future, pin::Pin},
};

pub trait Sellable: Send + Sync + 'static {
    type Output;
    fn build_sell_ix(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Instruction>>> + Send + 'static>>;

    fn get_timestamp(&self) -> Option<i64>;
}   
