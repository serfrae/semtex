use {
    crate::{config::ClientConfig, error::Result},
    std::{future::Future, pin::Pin},
};

pub trait GetAccountDetails {
    type Output;
    fn get_account_details(
        &mut self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Self::Output>> + Send + '_>>;
}
