use {
    crate::{config::ClientConfig, error::Result},
    solana_sdk::instruction::Instruction,
    std::{future::Future, pin::Pin},
};

pub trait Buyable {
    type Output;
    fn build_buy_ix(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Instruction>>> + Send + 'static>>;

    fn set_timestamp(&mut self, timestamp: i64);
}
