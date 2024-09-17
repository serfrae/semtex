use {
    super::Subscribable,
    crate::{
        config::SolanaConfig,
        constants::{FLUXBEAM, METEORA, MOONSHOT, PUMP_FUN, RAYDIUM_V4},
        error::Result,
    },
    crossbeam_channel::Receiver,
    solana_client::{
        pubsub_client::{LogsSubscription, PubsubClient, PubsubClientSubscription},
        rpc_config::{RpcTransactionLogsConfig, RpcTransactionLogsFilter},
    },
    solana_rpc_client_api::response::{Response, RpcLogsResponse},
    solana_sdk::commitment_config::CommitmentConfig,
    tracing::info,
};

impl Subscribable for LogsSubscription {
    type Output = Response<RpcLogsResponse>;

    fn subscribe(
        config: &SolanaConfig,
    ) -> Result<(
        PubsubClientSubscription<Self::Output>,
        Receiver<Self::Output>,
    )> {
        let url = config.get_ws_url();

        let log_filter = RpcTransactionLogsFilter::Mentions(vec![
            FLUXBEAM.to_string(),
            METEORA.to_string(),
            MOONSHOT.to_string(),
            PUMP_FUN.to_string(),
            RAYDIUM_V4.to_string(),
        ]);
        let log_config = RpcTransactionLogsConfig {
            commitment: Some(CommitmentConfig::finalized()),
        };

        info!("Subscribing to logs...");
        let (log_subscription, log_rx) =
            PubsubClient::logs_subscribe(url.as_str(), log_filter, log_config)?;

        Ok((log_subscription, log_rx))
    }
}
