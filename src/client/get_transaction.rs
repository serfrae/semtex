use {
    super::Gettable,
    crate::{
        config::ClientConfig,
        error::{Result, SemtexError},
        types::*,
    },
    solana_client::nonblocking::rpc_client::RpcClient,
    solana_rpc_client_api::config::RpcTransactionConfig,
    solana_sdk::{commitment_config::CommitmentConfig, signature::Signature},
    solana_transaction_status::*,
    std::{future::Future, pin::Pin},
    tokio::time::{sleep, timeout, Duration},
};

impl Gettable for (Protocol, Signature) {
    type Output = ();
    fn get(
        input: (Protocol, Signature),
        config: &ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Self::Output>> + Send + 'static>> {
        let url = config.get_url();
        let max_retries = 3;
        let retry_delay = Duration::from_millis(500);
        let total_timeout = Duration::from_secs(10);
        let (protocol, signature) = input;

        Box::pin(async move {
            let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

            let txn_future = async {
                let mut retries = 0;
                loop {
                    match client
                        .get_transaction_with_config(
                            &signature,
                            RpcTransactionConfig {
                                encoding: Some(UiTransactionEncoding::JsonParsed),
                                commitment: Some(CommitmentConfig::confirmed()),
                                max_supported_transaction_version: Some(0),
                            },
                        )
                        .await
                    {
                        Ok(txn) => return Ok(txn),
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

            let txn = match timeout(total_timeout, txn_future).await {
                Ok(txn) => txn,
                Err(_) => Err(SemtexError::Timeout),
            };

            match txn?.transaction.transaction {
                EncodedTransaction::Json(ui_txn) => match ui_txn.message {
                    UiMessage::Parsed(ui_msg) => {
                        match &ui_msg.instructions[protocol.get_ix_idx()] {
                            UiInstruction::Compiled(_ui_comp_ix) => unimplemented!(),
                            UiInstruction::Parsed(ui_parsed_ix) => match ui_parsed_ix {
                                UiParsedInstruction::Parsed(parsed_ix) => {
                                    tracing::info!("{:?}", parsed_ix.parsed)
                                }
                                UiParsedInstruction::PartiallyDecoded(ui_partially_decoded_ix) => {
                                    tracing::info!("{:?}", &ui_partially_decoded_ix);
                                    let accounts =
                                        protocol.get_accounts(&ui_partially_decoded_ix.accounts);
                                    tracing::info!("{}, {:?}", signature, accounts);
                                }
                            },
                        }
                    }
                    UiMessage::Raw(_ui_raw_msg) => unimplemented!(),
                },
                _ => unimplemented!(),
            };

            Ok(())
        })
    }
}
