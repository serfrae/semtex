use {
    super::Processable,
    crate::{
        error::Result,
        pool::ThreadPool,
        worker::{Worker, WorkerHandle, WorkerManager},
    },
    std::{
        collections::HashMap,
        future::Future,
        pin::Pin,
        sync::{Arc, RwLock},
    },
};

pub struct ProcessingManager<T>
where
    T: Processable,
    T::Output: Send,
{
    pool: Arc<ThreadPool>,
    worker_threads: usize,
    workers: HashMap<u8, WorkerHandle>,
    rx: crossbeam_channel::Receiver<T>,
    tx: crossbeam_channel::Sender<T::Output>,
    busy_flag: Arc<RwLock<bool>>,
}

impl<T> ProcessingManager<T>
where
    T: Processable,
    T::Output: Send + 'static,
{
    pub fn new(
        rx: crossbeam_channel::Receiver<T>,
        tx: crossbeam_channel::Sender<T::Output>,
        worker_threads: usize,
        busy_flag: Arc<RwLock<bool>>,
    ) -> Self {
        let pool = Arc::new(ThreadPool::new(worker_threads));

        Self {
            pool,
            worker_threads,
            workers: HashMap::with_capacity(worker_threads),
            rx,
            tx,
            busy_flag,
        }
    }

    pub async fn initialize(&mut self) {
        tracing::info!("Initializing minimum workers");
        for i in 0..self.worker_threads - 1 {
            self.spawn_worker(i as u8).await;
            tracing::info!("Processing worker {} initialized", i);
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        self.initialize().await;
        let ctrl_c = tokio::spawn(async {
            tokio::signal::ctrl_c()
                .await
                .expect("Failed to listen for Ctrl+C");
            tracing::info!("Received Ctrl+C signal. Initiating shutdown...");
        });

        let _ = tokio::try_join!(ctrl_c);

        self.shutdown_all().await?;

        Ok(())
    }
}

impl<T> WorkerManager for ProcessingManager<T>
where
    T: Processable,
    T::Output: Send + 'static,
{
    fn spawn_worker(&mut self, id: u8) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let worker = ProcessingWorker::<T>::new(
                self.rx.clone(),
                self.tx.clone(),
                self.pool.clone(),
                self.busy_flag.clone(),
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

pub struct ProcessingWorker<T>
where
    T: Processable,
    T::Output: Send + 'static,
{
    rx: crossbeam_channel::Receiver<T>,
    tx: crossbeam_channel::Sender<T::Output>,
    busy_flag: Arc<RwLock<bool>>,
}

impl<T> ProcessingWorker<T>
where
    T: Processable,
    T::Output: Send + 'static,
{
    pub fn new(
        rx: crossbeam_channel::Receiver<T>,
        tx: crossbeam_channel::Sender<T::Output>,
        pool: Arc<ThreadPool>,
        busy_flag: Arc<RwLock<bool>>,
    ) -> WorkerHandle {
        WorkerHandle::new(Self { rx, tx, busy_flag }, pool)
    }
}

impl<T> Worker for ProcessingWorker<T>
where
    T: Processable,
    T::Output: Send + 'static,
{
    fn run(self) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>> {
        Box::pin(async move {
            loop {
                match self.rx.recv() {
                    Ok(data) => {
                        match self.busy_flag.read() {
                            Ok(flag) => {
                                if *flag {
                                    continue;
                                }
                            }
                            Err(e) => {
                                tracing::error!("Error reading busy flag: {}", e);
                                continue;
                            }
                        }

                        let output = match data.process() {
                            Some(data) => data,
                            None => {
                                tokio::task::yield_now().await;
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
                        tracing::error!("Processing error: {}", e);
                        tokio::task::yield_now().await;
                    }
                }
            }
        })
    }
}
