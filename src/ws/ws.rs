use {
    super::{Subscribable, SubscriptionConfig},
    crate::{
        config::SolanaConfig,
        error::Result,
        pool::ThreadPool,
        worker::{Worker, WorkerHandle, WorkerManager},
    },
    crossbeam::channel::{bounded, Receiver},
    std::{collections::HashMap, future::Future, pin::Pin, sync::Arc},
    tracing::{error, info},
};

pub struct WsManager<T: Subscribable> {
    pub config: SolanaConfig,
    pub tx: crossbeam_channel::Sender<T::Output>,
    pub pool: Arc<ThreadPool>,
    pub workers: HashMap<u8, WorkerHandle>,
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
            workers: HashMap::with_capacity(num_workers),
        }
    }

    pub async fn initialize(&mut self) {
        info!("Initialiazing minimum workers");
        // We use the lenth of the `dex_keys` array to initialize the minimum number of workers as
        // internal implementation details of `HashMap` initializes its capacity in powers of 2 for
        // certain optimisations leading to an out of bounds error if `workers.capacity()` is used
        // instead
        for i in 0..self.config.dex_keys.len() {
            info!("Initiailizing worker: {}", i);
            self.spawn_worker(i as u8).await;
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
    fn spawn_worker(&mut self, id: u8) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let sub_config = SubscriptionConfig {
                id,
                rpc_url: self.config.rpc_url.clone(),
                api_key: self.config.api_key.clone(),
                account: self.config.dex_keys[id as usize].to_string(),
            };

            let worker = WsClient::<T>::new(sub_config, self.tx.clone(), self.pool.clone());

            self.workers.insert(id, worker);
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

            for (_, handle) in self.workers.drain() {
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
    pub config: SubscriptionConfig,
    pub tx: crossbeam_channel::Sender<T::Output>,
}

impl<T> WsClient<T>
where
    T: Subscribable,
    T::Output: Send + 'static,
{
    pub fn new(
        config: SubscriptionConfig,
        tx: crossbeam_channel::Sender<T::Output>,
        pool: Arc<ThreadPool>,
    ) -> WorkerHandle {
        WorkerHandle::new(Self { config, tx }, pool)
    }

    /// Starts the websocket subscription with ctrl+c for shutdown
    pub async fn subscribe(&self) -> Result<()> {
        let (_sub, rx) = T::subscribe(&self.config)?;
        info!("Listening for updates...");

        let (stop_tx, stop_rx) = bounded::<()>(1);

        let rpc_tx = self.tx.clone();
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
        tx: crossbeam_channel::Sender<T::Output>,
        rx: Receiver<T::Output>,
        stop_rx: Receiver<()>,
    ) {
        loop {
            crossbeam::select! {
                recv(rx) -> result => {
                    match result {
                        Ok(response) => {
                            match tx.send(response) {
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
    fn run(self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>> {
        Box::pin(async move { self.subscribe().await })
    }
}
