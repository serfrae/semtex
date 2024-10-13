use {
    crate::{config::ClientConfig, error::Result, sellable::Sellable},
    std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, RwLock,
    },
    tokio::{sync::mpsc, task::JoinHandle},
};

pub enum PositionManagerFlag {
    Run,
    Stop,
    Drain,
    DrainWithdraw,
}

pub struct PositionManager<T: Sellable + 'static + Send + Sync> {
    config: ClientConfig,
    recv_handle: Option<JoinHandle<()>>,
    read_handle: Option<JoinHandle<()>>,
    positions: Arc<RwLock<Vec<(i64, T)>>>,
    rx: crossbeam_channel::Receiver<(i64, T)>,
    position_duration: i64,
    run_rx: mpsc::Receiver<PositionManagerFlag>,
    shutdown_signal: Arc<AtomicBool>,
}

impl<T> PositionManager<T>
where
    T: Sellable + 'static + Send + Sync,
{
    pub fn new(
        config: ClientConfig,
        rx: crossbeam_channel::Receiver<(i64, T)>,
        duration: i64,
        run_rx: mpsc::Receiver<PositionManagerFlag>,
    ) -> Self {
        let positions: Arc<RwLock<Vec<(i64, T)>>> = Arc::new(RwLock::new(Vec::new()));
        let shutdown_signal = Arc::new(AtomicBool::new(false));

        Self {
            config,
            recv_handle: None,
            read_handle: None,
            positions,
            rx,
            position_duration: duration,
            run_rx,
            shutdown_signal,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        loop {
            tokio::select! {
                Some(flag) = self.run_rx.recv() => {
                    match flag {
                        PositionManagerFlag::Run => {
                            tracing::info!("Received run signal, starting position manager...");
                            self.shutdown_signal.store(false, Ordering::SeqCst);
                            self.run_tasks();
                        }
                        PositionManagerFlag::Stop => {
                            self.shutdown_signal.store(true, Ordering::SeqCst);
                            if let (Some(recv_handle), Some(read_handle)) =
                                (self.recv_handle.take(), self.read_handle.take())
                            {
                                let _ = tokio::try_join!(recv_handle, read_handle);
                            }
                        },
                        PositionManagerFlag::Drain => {
                            self.shutdown_signal.store(true, Ordering::SeqCst);
                            if let (Some(recv_handle), Some(read_handle)) =
                                (self.recv_handle.take(), self.read_handle.take())
                            {
                                let _ = tokio::try_join!(recv_handle, read_handle);
                            }
                            let _ = self.drain_positions().await;
                        }
                        PositionManagerFlag::DrainWithdraw => {
                            self.shutdown_signal.store(true, Ordering::SeqCst);
                            if let (Some(recv_handle), Some(read_handle)) =
                                (self.recv_handle.take(), self.read_handle.take())
                            {
                                let _ = tokio::try_join!(recv_handle, read_handle);
                            }
                            let _ = self.drain_withdraw().await;
                        }
                    }
                },
                _ = tokio::signal::ctrl_c() => {
                    tracing::info!("Received Ctrl+C signal, shutting down...");
                    self.shutdown_signal.store(true, Ordering::SeqCst);
                    return Ok(());
                }
            }
        }
    }

    pub fn run_tasks(&mut self) {
        tracing::info!("Running position manager...");
        let positions = Arc::clone(&self.positions);
        let rx = self.rx.clone();
        let recv_signal = Arc::clone(&self.shutdown_signal);
        let read_signal = Arc::clone(&self.shutdown_signal);

        self.recv_handle = Some(tokio::spawn(async move {
            while !recv_signal.load(Ordering::SeqCst) {
                match rx.try_recv() {
                    Ok(data) => match positions.write() {
                        Ok(mut positions) => positions.push(data),
                        Err(e) => tracing::error!("Error writing position: {}", e),
                    },
                    Err(crossbeam_channel::TryRecvError::Empty) => {
                        tokio::task::yield_now().await;
                    }
                    Err(crossbeam_channel::TryRecvError::Disconnected) => {
                        tracing::error!("Channel disconnected, exiting recv loop...");
                        break;
                    }
                }
            }
            tracing::info!("Exiting recv loop...");
        }));

        self.read_handle = Some(tokio::spawn({
            let positions = Arc::clone(&self.positions);
            let position_duration = self.position_duration;
            let config = self.config.clone();
            async move {
                while !read_signal.load(Ordering::SeqCst) {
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
                                for i in to_sell.iter() {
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
                    tokio::task::yield_now().await;
                }
                tracing::info!("Exiting read loop...");
            }
        }));
    }

    async fn drain_positions(&mut self) -> Result<()> {
        tracing::info!("Draining positions...");
        let positions = Arc::clone(&self.positions);

        let mut futures = vec![];

        {
            let mut positions = match positions.write() {
                Ok(positions) => {
                    tracing::info!("Number of positions to drain: {}", positions.len());
                    positions
                }
                Err(e) => {
                    tracing::error!("Error acquiring write lock: {}", e);
                    return Ok(());
                }
            };

            for (_, account) in positions.drain(..) {
                let config = self.config.clone();
                let future = tokio::spawn(async move {
                    let res = account.execute_sell(config).await;
                    if let Err(e) = res {
                        tracing::error!("Error executing sell: {}", e);
                    }
                });
                futures.push(future);
            }
            positions.clear();
        }

        for future in futures {
            if let Err(e) = future.await {
                tracing::error!("Error awaiting sell task: {}", e);
            }
        }

        tracing::info!("Positions drained...");
        Ok(())
    }

    async fn drain_withdraw(&mut self) -> Result<()> {
        let _ = self.drain_positions().await;
        Ok(())
    }
}
