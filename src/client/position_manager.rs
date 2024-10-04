use {
    crate::{config::ClientConfig, sellable::Sellable},
    std::sync::{Arc, RwLock},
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

    pub fn run(mut self) {
        let positions = Arc::clone(&self.positions);

        self.recv_handle = Some(tokio::spawn(async move {
            loop {
                match self.rx.recv() {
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
                                    > chrono::Utc::now().timestamp()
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
                        match positions.write() {
                            Ok(mut positions) => {
                                for i in to_sell.iter().rev() {
                                    let (_, accounts) = positions.remove(*i);
                                    let config = config.clone();
                                    tokio::spawn(async move {
                                        let _ = accounts.execute_sell(config).await;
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
    }
}
