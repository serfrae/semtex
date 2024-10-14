use {
    crate::{
        config::{get_keypair_file, ClientConfig},
        error::{Result, SemtexError},
        protocols::{Buyable, Sellable, Side},
    },
    crossbeam_channel::{select, Receiver, Sender},
    solana_client::nonblocking::rpc_client::RpcClient,
    solana_sdk::{
        commitment_config::CommitmentConfig, instruction::Instruction, signature::Signer,
        transaction::Transaction,
    },
    std::future::Future,
    tokio::{
        task::JoinHandle,
        time::{Duration, Instant},
    },
};

pub struct TransactionManager<T>
where
    T: Buyable + Sellable + Side + Clone + Send + Sync + 'static,
{
    pos_rx: Receiver<T>,
    txn_tx: Sender<Vec<T>>,
    client_config: ClientConfig,
    build_handle: Option<JoinHandle<()>>,
    txn_handle: Option<JoinHandle<()>>,
}

impl<T> TransactionManager<T>
where
    T: Buyable + Sellable + Side + Clone + Send + Sync + 'static,
{
    pub fn new(pos_rx: Receiver<T>, txn_tx: Sender<Vec<T>>, client_config: ClientConfig) -> Self {
        Self {
            pos_rx,
            txn_tx,
            client_config,
            build_handle: None,
            txn_handle: None,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        self.run_tasks();

        let ctrl_c = tokio::spawn(async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for ctrl-c");
        });

        let _ = tokio::try_join!(ctrl_c);

        Ok(())
    }

    fn run_tasks(&mut self) {
        tracing::info!("Starting transaction manager tasks...");
        let ix_recv = self.pos_rx.clone();
        let txn_tx = self.txn_tx.clone();
        let (ixs_tx, ixs_rx) = crossbeam_channel::unbounded();
        let client_config = self.client_config.clone();

        self.build_handle = Some(tokio::spawn(async move {
            let timeout_duration = Duration::from_millis(400);
            loop {
                let start = Instant::now();

                loop {
                    let mut ixs: Vec<T> = Vec::with_capacity(9);
                    let remaining_time = timeout_duration.checked_sub(start.elapsed()).unwrap();
                    select! {
                        recv(ix_recv) -> ix => {
                            match ix {
                                Ok(ix) => {
                                    ixs.push(ix);

                                    if ixs.len() == 20 {
                                        tracing::info!("Sending instructions to transaction task...");
                                        match ixs_tx.send(ixs.clone()) {
                                            Ok(_) => ixs.clear(),
                                            Err(e) => {
                                                tracing::error!("Error sending instructions: {:?}", e);
                                                break;
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    tracing::error!("Error receiving instructions: {:?}", e);
                                    break;
                                }
                            }
                        }

                        default(remaining_time) => {
                            if !ixs.is_empty() {
                                tracing::info!("Sending instructions to transaction task...");
                                match ixs_tx.send(ixs.clone()) {
                                    Ok(_) => ixs.clear(),
                                    Err(e) => {
                                        tracing::error!("Error sending instructions: {:?}", e);
                                        break;
                                    }
                                }
                            }
                        }
                    }

                    if start.elapsed() >= timeout_duration && !ixs.is_empty() {
                        tracing::info!("Timeout reached, sending remaining instructions to transaction task...");
                        if let Err(e) = ixs_tx.send(ixs.clone()) {
                            tracing::error!("Error sending instructions: {:?}", e);
                        }
                        ixs.clear();
                        break;
                    }
                }
            }
        }));

        self.txn_handle = Some(tokio::spawn({
            let client_config = client_config.clone();
            let pos_tx = txn_tx.clone();
            async move {
                loop {
                    match ixs_rx.recv() {
                        Ok(ixs) => {
                            let client_config = client_config.clone();
                            let pos_tx = pos_tx.clone();
                            let _ = tokio::spawn(async move {
                                let mut instructions: Vec<Instruction> = Vec::with_capacity(18);
                                let mut buys: Vec<T> = Vec::with_capacity(9);

                                for mut ix in ixs.into_iter() {
                                    if ix.is_buy() {
                                        match ix.clone().build_buy_ix(client_config.clone()).await {
                                            Ok(buy_ix) => instructions.extend(buy_ix),
                                            Err(e) => {
                                                tracing::error!(
                                                    "Error building buy instruction: {:?}",
                                                    e
                                                );
                                                continue;
                                            }
                                        };
                                        ix.set_sell();
                                        buys.push(ix);
                                    } else {
                                        match ix.build_sell_ix(client_config.clone()).await {
                                            Ok(sell_ix) => instructions.extend(sell_ix),
                                            Err(e) => {
                                                tracing::error!(
                                                    "Error building sell instruction: {:?}",
                                                    e
                                                );
                                                continue;
                                            }
                                        };
                                    }
                                }

                                let url = client_config.get_url();
                                let client = RpcClient::new_with_commitment(
                                    url,
                                    CommitmentConfig::confirmed(),
                                );
                                let keypair = match get_keypair_file() {
                                    Ok(kp) => kp,
                                    Err(e) => {
                                        tracing::error!("Error getting keypair: {:?}", e);
                                        return;
                                    }
                                };
                                let pubkey = keypair.pubkey();
                                let blockhash = TransactionManager::<T>::retry_with_backoff(
                                    5,
                                    1000,
                                    || async {
                                        client
                                            .get_latest_blockhash()
                                            .await
                                            .map_err(SemtexError::SolanaClientError)
                                    },
                                )
                                .await;

                                let blockhash = match blockhash {
                                    Ok(blockhash) => blockhash,
                                    Err(e) => {
                                        tracing::error!("Error getting blockhash: {:?}", e);
                                        return;
                                    }
                                };

                                let tx = Transaction::new_signed_with_payer(
                                    &instructions,
                                    Some(&pubkey),
                                    &[&keypair],
                                    blockhash,
                                );

                                let signature = TransactionManager::<T>::retry_with_backoff(
                                    5,
                                    1000,
                                    || async {
                                        client
                                            .send_and_confirm_transaction(&tx)
                                            .await
                                            .map_err(SemtexError::SolanaClientError)
                                    },
                                )
                                .await;

                                match signature {
                                    Ok(signature) => {
                                        tracing::info!("Txn Signature: {:?}", signature);
                                    }
                                    Err(e) => {
                                        tracing::error!("Error receiving position: {:?}", e);
                                        return;
                                    }
                                }

                                for buy in buys.iter_mut() {
                                    buy.set_timestamp(chrono::Utc::now().timestamp());
                                }

                                match pos_tx.send(buys) {
                                    Ok(_) => {}
                                    Err(e) => {
                                        tracing::error!("Error sending positions: {:?}", e);
                                    }
                                }
                            });
                        }
                        Err(e) => {
                            tracing::error!("Error receiving position: {:?}", e);
                            tokio::task::yield_now().await;
                        }
                    }
                }
            }
        }));
    }

    async fn retry_with_backoff<F, Fut, U>(
        max_retries: usize,
        delay_ms: u64,
        mut task: F,
    ) -> Result<U>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<U>>,
    {
        let mut retries = 0;
        loop {
            match task().await {
                Ok(res) => return Ok(res),
                Err(e) if retries < max_retries => {
                    retries += 1;
                    tracing::warn!("Error: {}. Retrying...", e);
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                Err(e) => return Err(e),
            }
        }
    }
}
