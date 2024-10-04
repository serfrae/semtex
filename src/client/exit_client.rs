use {crate::config::ClientConfig, solana_sdk::pubkey::Pubkey, tokio::task::JoinHandle};

//pub struct PositionManager {
//    config: ClientConfig,
//    worker_handle: JoinHandle<()>,
//    positions: Vec<(i64, Vec<Pubkey>)>,
//}
//
//impl PositionManager {
//    pub fn new(config: ClientConfig, rx: crossbeam_channel::Receiver<(i64, Vec<Pubkey>)>) -> Self {
//        let positions: Vec<(i64, Vec<Pubkey>)> = Vec::new();
//
//        let recv_handle: JoinHandle<()> = tokio::spawn(async move {
//            let mut rx = rx.clone();
//
//            loop {
//                match rx.recv() {
//                    Ok(data) => {
//                        let _: JoinHandle<()> = tokio::spawn(async move {
//
//                        });
//                    }
//                    Err(e) => {
//                        tracing::error!("Error getting position: {}", e);
//                        tokio::task::yield_now().await;
//                    }
//                }
//            }
//        });
//
//        Self {
//            config,
//            worker_handle,
//            positions,
//        }
//    }
//}
