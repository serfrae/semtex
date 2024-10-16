use {
    crate::{error::Result, sellable::Sellable},
    std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, RwLock,
    },
    tokio::{sync::mpsc, task::JoinHandle},
};

pub enum PositionFlag {
    Run,
    Stop,
    Drain,
    DrainWithdraw,
}

pub struct PositionManager<T: Sellable + 'static + Send + Sync> {
    recv_handle: Option<JoinHandle<()>>,
    read_handle: Option<JoinHandle<()>>,
    positions: Arc<RwLock<Vec<T>>>,
    txn_rx: crossbeam_channel::Receiver<Vec<T>>,
    pos_tx: crossbeam_channel::Sender<T>,
    position_duration: i64,
    run_rx: mpsc::Receiver<PositionFlag>,
    shutdown_signal: Arc<AtomicBool>,
}

impl<T> PositionManager<T>
where
    T: Sellable + 'static + Send + Sync,
{
    pub fn new(
        txn_rx: crossbeam_channel::Receiver<Vec<T>>,
        pos_tx: crossbeam_channel::Sender<T>,
        duration: i64,
        run_rx: mpsc::Receiver<PositionFlag>,
    ) -> Self {
        let positions: Arc<RwLock<Vec<T>>> = Arc::new(RwLock::new(Vec::new()));
        let shutdown_signal = Arc::new(AtomicBool::new(false));

        Self {
            recv_handle: None,
            read_handle: None,
            positions,
            txn_rx,
            pos_tx,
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
                        PositionFlag::Run => {
                            tracing::info!("Received run signal, starting position manager...");
                            self.shutdown_signal.store(false, Ordering::SeqCst);
                            self.run_tasks();
                        }
                        PositionFlag::Stop => {
                            self.shutdown_signal.store(true, Ordering::SeqCst);
                            if let (Some(recv_handle), Some(read_handle)) =
                                (self.recv_handle.take(), self.read_handle.take())
                            {
                                let _ = tokio::try_join!(recv_handle, read_handle);
                            }
                        },
                        PositionFlag::Drain => {
                            self.shutdown_signal.store(true, Ordering::SeqCst);
                            if let (Some(recv_handle), Some(read_handle)) =
                                (self.recv_handle.take(), self.read_handle.take())
                            {
                                let _ = tokio::try_join!(recv_handle, read_handle);
                            }
                            let _ = self.drain_positions().await;
                        }
                        PositionFlag::DrainWithdraw => {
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
        let rx = self.txn_rx.clone();
        let recv_signal = Arc::clone(&self.shutdown_signal);
        let read_signal = Arc::clone(&self.shutdown_signal);

        self.recv_handle = Some(tokio::spawn(async move {
            while !recv_signal.load(Ordering::SeqCst) {
                match rx.try_recv() {
                    Ok(data) => match positions.write() {
                        Ok(mut positions) => positions.extend(data),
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
            let pos_tx = self.pos_tx.clone();
            async move {
                while !read_signal.load(Ordering::SeqCst) {
                    let to_sell: Vec<_> = match positions.read() {
                        Ok(positions) => positions
                            .iter()
                            .enumerate()
                            .filter_map(|(i, position)| {
                                if (position.get_timestamp().unwrap() + position_duration)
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
                                    let position = positions.remove(*i);
                                    if let Err(e) = pos_tx.send(position) {
                                        tracing::error!("Error sending position to sell: {}", e);
                                    }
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

            for position in positions.drain(..) {
                if let Err(e) = self.pos_tx.send(position) {
                    tracing::error!("Error sending position to sell: {}", e);
                }
            }
            positions.clear();
        }

        tracing::info!("Positions drained...");
        Ok(())
    }

    async fn drain_withdraw(&mut self) -> Result<()> {
        let _ = self.drain_positions().await;
        Ok(())
    }
}
