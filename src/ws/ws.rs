use {
    super::Subscribable,
    crate::config::SolanaConfig,
    crate::error::Result,
    crossbeam::channel::{bounded, Receiver},
    tracing::{error, info},
};

/// Websocket client to listen for updates is generic over the trait `Subscribable` for reuse and
/// extensibility ctrl+c handler implemented for graceful shutdown
pub struct WsClient<T: Subscribable> {
    pub config: SolanaConfig,
    pub rpc_tx: crossbeam_channel::Sender<T::Output>,
}

impl<T: Subscribable> WsClient<T> {
    pub fn new(config: SolanaConfig, rpc_tx: crossbeam_channel::Sender<T::Output>) -> Self {
        Self { config, rpc_tx }
    }

    /// Starts the websocket subscription with ctrl+c for shutdown
    pub async fn subscribe(&self) -> Result<()> {
        let (_sub, rx) = T::subscribe(&self.config)?;
        info!("Listening for updates...");

        let (stop_tx, stop_rx) = bounded::<()>(1);

        let rpc_tx = self.rpc_tx.clone();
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
