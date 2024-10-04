use {
    crate::{config::ClientConfig, sellable::Sellable},
    solana_sdk::pubkey::Pubkey,
    std::sync::{Arc, RwLock},
    tokio::task::JoinHandle,
};

pub struct PositionManager<T: Sellable + 'static + Send + Sync> {
    config: ClientConfig,
    worker_handle: JoinHandle<()>,
    positions: Arc<RwLock<Vec<(i64, Vec<T>)>>>,
}

impl<T> PositionManager<T>
where
    T: Sellable + 'static + Send + Sync,
{
    pub fn new(config: ClientConfig, rx: crossbeam_channel::Receiver<(i64, Vec<T>)>) -> Self {
        let positions: Arc<RwLock<Vec<(i64, Vec<T>)>>> = Arc::new(RwLock::new(Vec::new()));

        let recv_handle: JoinHandle<()> = tokio::spawn(async move {
            let mut rx = rx.clone();

            loop {
                match rx.recv() {
                    Ok(data) => {
                        let _: JoinHandle<()> = tokio::spawn(async move {
                            let mut positions = positions.write().unwrap();
                            positions.push(data);
                        });
                    }
                    Err(e) => {
                        tracing::error!("Error getting position: {}", e);
                        tokio::task::yield_now().await;
                    }
                }
            }
        });

        let read_handle: JoinHandle<()> = tokio::spawn(async move {
            loop {
                let positions = positions.read().unwrap();
                for (execution_timestamp, accounts) in positions.iter() {
                    if (execution_timestamp + 120) > &chrono::Utc::now().timestamp() {
                        let sell = positions.remove(&execution_timestamp);
                    }
                    let _: JoinHandle<()> = tokio::spawn(async move {
                        for account in accounts.iter() {
                            let _: JoinHandle<()> = tokio::spawn(async move {
                                let _: () = account.execute_sell(config.clone()).await.unwrap();
                            });
                        }
                    });
                }
            }
        });

        Self {
            config,
            worker_handle,
            positions,
        }
    }
}
