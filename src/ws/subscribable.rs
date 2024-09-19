use {
    crate::{config::SubscriptionConfig, error::Result},
    crossbeam_channel::Receiver,
    serde::de::DeserializeOwned,
    solana_client::pubsub_client::PubsubClientSubscription,
};

/// Trait to ensure that websocket clients can be generic over any type that implements
/// this trait
pub trait Subscribable: Sized + 'static {
    type Output: DeserializeOwned + Send;
    fn subscribe(
        config: &SubscriptionConfig,
    ) -> Result<(
        PubsubClientSubscription<Self::Output>,
        Receiver<Self::Output>,
    )>;
}
