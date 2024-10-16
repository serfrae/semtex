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
    std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, future::Future},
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
    fee_flag: Arc<AtomicBool>,
    build_handle: Option<JoinHandle<()>>,
    txn_handle: Option<JoinHandle<()>>,
}

impl<T> TransactionManager<T>
where
    T: Buyable + Sellable + Side + Clone + Send + Sync + 'static,
{
    pub fn new(pos_rx: Receiver<T>, txn_tx: Sender<Vec<T>>, client_config: ClientConfig, fee_flag: Arc<AtomicBool>) -> Self {
        Self {
            pos_rx,
            txn_tx,
            client_config,
            fee_flag,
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
        let (ixs_tx, ixs_rx) = crossbeam_channel::unbounded::<Vec<T>>();
        let client_config = self.client_config.clone();

        self.build_handle = Some(tokio::spawn(async move {
            let timeout_duration = Duration::from_millis(10000);
            loop {
                let mut start: Option<Instant> = None;
                let mut ixs: Vec<T> = Vec::with_capacity(4);

                loop {
                    let remaining_time = match start {
                        Some(start_time) => {
                            match timeout_duration.checked_sub(start_time.elapsed()) {
                                Some(remaining_time) => remaining_time,
                                None => Duration::from_millis(0),
                            }
                        }
                        None => Duration::from_millis(u64::MAX),
                    };

                    select! {
                        recv(ix_recv) -> ix => {
                            match ix {
                                Ok(ix) => {
                                    ixs.push(ix);

                                    if start.is_none() {
                                        start = Some(Instant::now());
                                    }

                                    if ixs.len() == 4 {
                                        tracing::info!("Sending instructions to transaction task...");
                                        match ixs_tx.send(ixs.clone()) {
                                            Ok(_) => ixs.clear(),
                                            Err(e) => {
                                                tracing::error!("Error sending instructions: {:?}", e);
                                                break;
                                            }
                                        }
                                        start = None;
                                    }
                                }
                                Err(e) => {
                                    tracing::error!("Error receiving instructions: {:?}", e);
                                    break;
                                }
                            }
                        }

                        default(remaining_time) => {
                            if let Some(start_time) = start {
                                if start_time.elapsed() >= timeout_duration && !ixs.is_empty() {
                                    tracing::info!("Timeout reached, sending remaining instructions to transaction task...");
                                    if let Err(e) = ixs_tx.send(ixs.clone()) {
                                        tracing::error!("Error sending instructions: {:?}", e);
                                    }
                                    ixs.clear();
                                    start = None;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }));

        self.txn_handle = Some(tokio::spawn({
            let client_config = client_config.clone();
            let pos_tx = txn_tx.clone();
            let fee_flag = Arc::clone(&self.fee_flag);
            async move {
                loop {
                    match ixs_rx.recv() {
                        Ok(ixs) => {
                            let client_config = client_config.clone();
                            let pos_tx = pos_tx.clone();
                            let fee_flag = Arc::clone(&fee_flag);
                            let _ = tokio::spawn(async move {
                                let mut instructions: Vec<Instruction> = Vec::with_capacity(6);
                                let mut buys: Vec<T> = Vec::with_capacity(10);

                                if fee_flag.load(Ordering::SeqCst) {
                                    instructions.push(
                                        solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_limit(
                                            600_000,
                                        ));
                                    instructions.push(
                                        solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_price(
                                            880_000,
                                        ));
                                }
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

                                let signature = TransactionManager::<T>::retry_with_backoff(
                                    5,
                                    2000,
                                    || async {
                                        let blockhash = client.get_latest_blockhash().await;
                                        match blockhash {
                                            Ok(hash) => {
                                                let tx = Transaction::new_signed_with_payer(
                                                    &instructions,
                                                    Some(&pubkey),
                                                    &[&keypair],
                                                    hash,
                                                );
                                                tracing::info!(
                                                    "Sending txn with ixs {:?}",
                                                    instructions
                                                );
                                                client
                                                    .send_and_confirm_transaction(&tx)
                                                    .await
                                                    .map_err(SemtexError::SolanaClientError)
                                            }
                                            Err(e) => Err(SemtexError::SolanaClientError(e)),
                                        }
                                    },
                                )
                                .await;

                                match signature {
                                    Ok(signature) => {
                                        tracing::info!("Txn Signature: {:?}", signature);
                                        for buy in buys.iter_mut() {
                                            buy.set_timestamp(chrono::Utc::now().timestamp());
                                        }
                                        if let Err(e) = pos_tx.send(buys) {
                                            tracing::error!("Error sending positions: {:?}", e);
                                        }
                                    }
                                    Err(e) => {
                                        tracing::error!("Error sending transaction: {:?}", e);
                                        return;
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
