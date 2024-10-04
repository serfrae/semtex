use {
    super::Gettable,
    crate::{
        config::ClientConfig,
        error::{Result, SemtexError},
        protocols::{Buyable, GetAccountDetails},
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
    type Output = (i64, Accounts);
    fn get(
        input: (Protocol, Signature),
        config: ClientConfig,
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

            let accounts = match txn?.transaction.transaction {
                EncodedTransaction::Json(ui_txn) => match ui_txn.message {
                    UiMessage::Parsed(ui_msg) => {
                        if !protocol.check_len(&ui_msg.instructions) {
                            tracing::warn!("Not enough instructions in retrieved transaction");
                            return Err(SemtexError::NotEnoughInstructions(signature));
                        }
                        match &ui_msg.instructions[protocol.get_ix_idx()] {
                            UiInstruction::Parsed(ui_parsed_ix) => match ui_parsed_ix {
                                UiParsedInstruction::PartiallyDecoded(ui_partially_decoded_ix) => {
                                    protocol.get_accounts(&ui_partially_decoded_ix.accounts)
                                }
                                UiParsedInstruction::Parsed(parsed_ix) => {
                                    tracing::warn!("UiParsedInstruction::Parsed");
                                    tracing::warn!("{:?}", parsed_ix);
                                    tracing::warn!("{:?}", parsed_ix.parsed);
                                    return Err(SemtexError::UnhandledType);
                                }
                            },
                            _ => {
                                tracing::warn!("UiInstruction::Compiled");
                                return Err(SemtexError::UnhandledType);
                            }
                        }
                    }
                    _ => {
                        tracing::warn!("UiMessage::Raw");
                        return Err(SemtexError::UnhandledType);
                    }
                },
                _ => {
                    tracing::warn!("EncodedTransaction::NotJson");
                    return Err(SemtexError::UnhandledType);
                }
            };

            let mut accounts = accounts?;
            accounts.get_account_details(config.clone()).await?;
            accounts.clone().execute_buy(config.clone()).await?;
            let timestamp = chrono::Utc::now().timestamp();

            Ok((timestamp, accounts))
        })
    }
}
