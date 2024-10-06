use {
    crate::{config::ClientConfig, error::Result, sellable::Sellable},
    std::{
        future::Future,
        pin::Pin,
        sync::{Arc, RwLock},
    },
    tokio::task::JoinHandle,
};

pub struct PositionManager<T: Sellable + 'static + Send + Sync> {
    config: ClientConfig,
    recv_handle: Option<JoinHandle<()>>,
    read_handle: Option<JoinHandle<()>>,
    positions: Arc<RwLock<Vec<(i64, T)>>>,
    rx: crossbeam_channel::Receiver<(i64, T)>,
    position_duration: i64,
}

impl<T> PositionManager<T>
where
    T: Sellable + 'static + Send + Sync,
{
    pub fn new(
        config: ClientConfig,
        rx: crossbeam_channel::Receiver<(i64, T)>,
        duration: i64,
    ) -> Self {
        let positions: Arc<RwLock<Vec<(i64, T)>>> = Arc::new(RwLock::new(Vec::new()));

        Self {
            config,
            recv_handle: None,
            read_handle: None,
            positions,
            rx,
            position_duration: duration,
        }
    }

    pub async fn run(mut self) -> Result<()> {
        tracing::info!("Running position manager...");
        let positions = Arc::clone(&self.positions);
        let rx = self.rx.clone();

        self.recv_handle = Some(tokio::spawn(async move {
            loop {
                match rx.recv() {
                    Ok(data) => match positions.write() {
                        Ok(mut positions) => {
                            positions.push(data);
                        }
                        Err(e) => {
                            tracing::error!("Error writing position: {}", e);
                        }
                    },
                    Err(e) => {
                        tracing::error!("Error getting position: {}", e);
                        tokio::task::yield_now().await;
                    }
                }
            }
        }));

        self.read_handle = Some(tokio::spawn({
            let positions = Arc::clone(&self.positions);
            let position_duration = self.position_duration;
            let config = self.config.clone();
            async move {
                loop {
                    let to_sell: Vec<_> = match positions.read() {
                        Ok(positions) => positions
                            .iter()
                            .enumerate()
                            .filter_map(|(i, (execution_timestamp, _accounts))| {
                                if (execution_timestamp + position_duration)
                                    < chrono::Utc::now().timestamp()
                                {
                                    Some(i)
                                } else {
                                    None
                                }
                            })
                            .collect(),
                        Err(e) => {
                            tracing::error!("Error acquiring read lock: {}", e);
                            continue;
                        }
                    };

                    if !to_sell.is_empty() {
                        tracing::info!("Positions to sell: {:?}", to_sell);
                        match positions.write() {
                            Ok(mut positions) => {
                                tracing::debug!("Acquired write lock");
                                for i in to_sell.iter().rev() {
                                    tracing::info!("Selling position: {}", i);
                                    let (_, accounts) = positions.remove(*i);
                                    let config = config.clone();
                                    tokio::spawn(async move {
                                        tracing::debug!("Thread spawned to execute sell...");
                                        let res = accounts.execute_sell(config).await;
                                        if let Err(e) = res {
                                            tracing::debug!("Error executing sell: {}", e);
                                        }
                                    });
                                }
                            }
                            Err(e) => {
                                tracing::error!("Error acquiring write lock: {}", e);
                            }
                        }
                    }
                }
            }
        }));

        let ctrl_c = tokio::spawn(async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for Ctrl+C event");
            tracing::info!("Received Ctrl+C signal, shutting down...");
        });

        let _ = tokio::try_join!(ctrl_c);
        self.stop().await?;

        Ok(())
    }

    fn stop(&mut self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async {
            if let Some(handle) = self.recv_handle.take() {
                handle.abort();
            }

            if let Some(handle) = self.read_handle.take() {
                handle.abort();
            }

            Ok(())
        })
    }
}
