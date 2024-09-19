use {
    super::{Subscribable, SubscriptionConfig},
    crate::{
        config::SolanaConfig,
        error::Result,
        pool::ThreadPool,
        worker::{WorkerHandle, WorkerManager, Worker},
    },
    crossbeam::channel::{bounded, Receiver},
    std::{future::Future, pin::Pin, sync::Arc},
    tracing::{error, info},
};

pub struct WsManager<T: Subscribable> {
    pub config: SolanaConfig,
    pub tx: crossbeam_channel::Sender<T::Output>,
    pub pool: Arc<ThreadPool>,
    pub workers: Vec<WorkerHandle>,
}

impl<T> WsManager<T>
where
    T: Subscribable,
    T::Output: Send + 'static,
{
    pub fn new(config: SolanaConfig, tx: crossbeam_channel::Sender<T::Output>) -> Self {
        let num_workers = config.dex_keys.len();
        let pool = Arc::new(ThreadPool::new(num_workers));
        Self {
            config,
            tx,
            pool,
            workers: Vec::with_capacity(num_workers),
        }
    }

    pub async fn initialize(&mut self) {
        info!("Initialiazing minimum workers");
        for i in 0..self.workers.capacity() {
            info!("Initiailizing worker: {}", i);
            self.spawn_worker().await;
            info!("Worker initialized");
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        self.initialize().await;
        let ctrl_c = tokio::spawn(async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for Ctrl+C");
            info!("Received Ctrl+C signal. Initiating shutdown...");
        });

        let _ = tokio::try_join!(ctrl_c);

        self.shutdown_all().await?;

        Ok(())
    }
}

impl<T> WorkerManager for WsManager<T>
where
    T: Subscribable,
    T::Output: Send + 'static,
{
    fn spawn_worker(&mut self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let sub_config: SubscriptionConfig = SubscriptionConfig {
                rpc_url: self.config.rpc_url,
                api_key: self.config.api_key,
                account: "TODO".to_string(),
                tx: self.tx.clone(),

            };
            let worker = WsClient::new(
                sub_config,
                Arc::clone(&self.pool),
            );

            self.workers.push(worker);
        })
    }

    fn shutdown_worker(
        &mut self,
        handle: WorkerHandle,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async move {
            handle.shutdown().await?;
            Ok(())
        })
    }

    fn shutdown_all(&mut self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async move {
            let mut shutdown_tasks = Vec::new();

            for handle in self.workers.drain(..) {
                shutdown_tasks.push(handle.shutdown());
            }

            for task in shutdown_tasks {
                task.await?
            }

            Ok(())
        })
    }
}

/// Websocket client to listen for updates is generic over the trait `Subscribable` for reuse and
/// extensibility ctrl+c handler implemented for graceful shutdown
pub struct WsClient<T>
where
    T: Subscribable,
    T::Output: Send + 'static,
{
    pub config: SubscriptionConfig<T>,
}

impl<T> WsClient<T>
where
    T: Subscribable,
    T::Output: Send + 'static,
{
    pub fn new(config: SubscriptionConfig<T>, pool: Arc<ThreadPool>) -> WorkerHandle {
        WorkerHandle::new(
            Self { config },
            pool,
        )
    }

    /// Starts the websocket subscription with ctrl+c for shutdown
    pub async fn subscribe(&self) -> Result<()> {
        let (_sub, rx) = T::subscribe(&self.config)?;
        info!("Listening for updates...");

        let (stop_tx, stop_rx) = bounded::<()>(1);

        let rpc_tx = self.config.tx.clone();
        tokio::task::spawn_blocking(move || {
            Self::receive_loop(rpc_tx, rx, stop_rx);
        });

        tokio::signal::ctrl_c().await?;
        info!("Ctrl+C received, shutting down websocket...");
        let _ = stop_tx.send(());

        Ok(())
    }

    /// Receive loop for subscribed data. Will just continue to the next loop if an error
    /// is received. Stops on a stop signal
    fn receive_loop(
        rpc_tx: crossbeam_channel::Sender<T::Output>,
        rx: Receiver<T::Output>,
        stop_rx: Receiver<()>,
    ) {
        loop {
            crossbeam::select! {
                recv(rx) -> result => {
                    match result {
                        Ok(response) => {
                            match rpc_tx.send(response) {
                            Ok(_) => continue,
                            Err(e) => {
                                error!("Error sending data: {}", e);
                                continue
                            }
                        };
                        }
                        Err(e) => {
                            error!("Subscription channel closed: {}", e);
                            break;
                        }
                    }
                }
                recv(stop_rx) -> _ => {
                    info!("Stop signal received, exiting received loop");
                    break;
                }
            }
        }
    }
}

impl<T> Worker for WsClient<T>
    where
T: Subscribable,
    T::Output: Send + 'static,
{
    fn run(self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>>{
        Box::pin(async move {
            self.subscribe().await
        })
    }
}
