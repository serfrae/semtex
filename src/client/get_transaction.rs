use {
    super::Gettable,
    crate::{
        config::ClientConfig,
        error::{Result, SemtexError},
        types::Protocol,
    },
    solana_client::nonblocking::rpc_client::RpcClient,
    solana_rpc_client_api::config::RpcTransactionConfig,
    solana_sdk::{commitment_config::CommitmentConfig, signature::Signature},
    solana_transaction_status::{EncodedConfirmedTransactionWithStatusMeta, UiTransactionEncoding},
    std::{future::Future, pin::Pin},
    tokio::time::{sleep, timeout, Duration},
};

impl Gettable for (Protocol, Signature) {
    type Output = (Protocol, EncodedConfirmedTransactionWithStatusMeta);
    fn get(
        input: (Protocol, Signature),
        config: &ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Self::Output>> + Send + 'static>> {
        let url = config.get_url();

        Box::pin(async move {
            let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

            let max_retries = 3;
            let retry_delay = Duration::from_millis(500);
            let total_timeout = Duration::from_secs(10);

            tracing::info!("Attempting to retrieve transaction: {}", input.1);

            let retry_future = async {
                let mut retries = 0;
                loop {
                    match client
                        .get_transaction_with_config(
                            &input.1,
                            RpcTransactionConfig {
                                encoding: Some(UiTransactionEncoding::JsonParsed),
                                commitment: Some(CommitmentConfig::confirmed()),
                                max_supported_transaction_version: Some(0),
                            },
                        )
                        .await
                    {
                        Ok(tx) => return Ok((input.0, tx)),
                        Err(e) if retries < max_retries => {
                            retries += 1;
                            tracing::warn!(
                                "Error getting transaction (attempt {}): {}. Retrying...",
                                retries,
                                e
                            );
                            sleep(retry_delay).await;
                        }
                        Err(e) => return Err(SemtexError::from(e)),
                    }
                }
            };

            match timeout(total_timeout, retry_future).await {
                Ok(result) => {
                    tracing::info!("{:?}", result);
                    result
                }
                Err(_) => Err(SemtexError::Timeout),
            }
        })
    }
}
