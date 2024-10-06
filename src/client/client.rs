use {
    super::Gettable,
    crate::{
        config::ClientConfig,
        error::Result,
        pool::ThreadPool,
        worker::{Worker, WorkerHandle, WorkerManager},
    },
    std::{collections::HashMap, future::Future, pin::Pin, sync::{Arc, RwLock}},
};

pub struct RpcManager<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    config: ClientConfig,
    pool: Arc<ThreadPool>,
    worker_threads: usize,
    workers: HashMap<u8, WorkerHandle>,
    rx: crossbeam_channel::Receiver<T>,
    tx: crossbeam_channel::Sender<T::Output>,
    flag: Arc<RwLock<bool>>,
}

impl<T> RpcManager<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    pub fn new(
        config: ClientConfig,
        rx: crossbeam_channel::Receiver<T>,
        tx: crossbeam_channel::Sender<T::Output>,
        worker_threads: usize,
        flag: Arc<RwLock<bool>>,
    ) -> Self {
        let pool = Arc::new(ThreadPool::new(worker_threads));
        let workers = HashMap::with_capacity(worker_threads);
        Self {
            config,
            pool,
            worker_threads,
            workers,
            rx,
            tx,
            flag,
        }
    }

    pub async fn initialize(&mut self) {
        tracing::info!("Initializing RPC Workers...");
        for i in 0..self.worker_threads {
            self.spawn_worker(i as u8).await;
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        self.initialize().await;
        let ctrl_c = tokio::spawn(async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for Ctrl + C");
            tracing::info!("Received Ctrl+C signal, shutting down...");
        });
        let _ = tokio::try_join!(ctrl_c);

        self.shutdown_all().await?;

        Ok(())
    }
}

impl<T> WorkerManager for RpcManager<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    fn spawn_worker(&mut self, id: u8) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let worker = RpcClient::<T>::new(
                self.config.clone(),
                self.rx.clone(),
                self.tx.clone(),
                self.pool.clone(),
                self.flag.clone(),
            );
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
            let mut shutdown_tasks = Vec::with_capacity(self.worker_threads);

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

pub struct RpcClient<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    config: ClientConfig,
    rx: crossbeam_channel::Receiver<T>,
    tx: crossbeam_channel::Sender<T::Output>,
    flag: Arc<RwLock<bool>>,
}

impl<T> RpcClient<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    pub fn new(
        config: ClientConfig,
        rx: crossbeam_channel::Receiver<T>,
        tx: crossbeam_channel::Sender<T::Output>,
        pool: Arc<ThreadPool>,
        flag: Arc<RwLock<bool>>,
    ) -> WorkerHandle {
        WorkerHandle::new(Self { config, rx, tx, flag }, pool)
    }
}

impl<T> Worker for RpcClient<T>
where
    T: Gettable,
    T::Output: Send + 'static,
{
    fn run(self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>> {
        Box::pin(async move {
            loop {
                match self.rx.recv() {
                    Ok(data) => {
                        match self.flag.read() {
                            Ok(flag) => {
                                if !*flag {
                                    tracing::info!("Flag is false, skipping transaction...");
                                    continue;
                                }
                            }
                            Err(e) => {
                                tracing::error!("Error reading flag: {}", e);
                                continue;
                            }
                        }
                        let output = match T::get(data, self.config.clone()).await {
                            Ok(output) => output,
                            Err(e) => {
                                tracing::error!("Error getting transaction: {}", e);
                                continue;
                            }
                        };
                        match self.tx.send(output) {
                            Ok(_) => continue,
                            Err(e) => {
                                tracing::error!("Error sending to processor: {}", e);
                                continue;
                            }
                        }
                    }
                    Err(e) => {
                        tracing::error!("{}", e);
                        tokio::task::yield_now().await;
                    }
                }
            }
        })
    }
}
