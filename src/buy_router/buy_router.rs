use {
    crate::{config::ClientConfig, error::Result, sellable::Sellable},
    std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, RwLock,
    },
    tokio::{sync::mpsc, task::JoinHandle},
};

pub enum BuyFlag {
    Run,
    Stop,
}

pub struct BuyManager<T: Buyable + 'static + Send + Sync> {
    config: ClientConfig,
    recv_handle: Option<JoinHandle<()>>,
    read_handle: Option<JoinHandle<()>>,
    buys: Arc<RwLock<Vec<(i64, T)>>>,
    rx: crossbeam_channel::Receiver<(i64, T)>,
    run_rx: mpsc::Receiver<BuyFlag>,
}

/// When data is recv() start a countdown timer, if the timer reaches 0, or a maximum number of
/// buys are reached, execute the transaction. While the transaction is executing, we need to
/// create another thread to listen and build the next transaction.
///
/// NOTES: Might be a better idea to pass the trade duration into the execution of the buy as we
/// can decrement the duration based upon how long the trade takes to execute therefore matching it
/// closer the the desired timeframe for execution
///
/// The trade logic should also implement an increase in the priority fee if a trade fails to
/// confirm after 'n' tries.
///
/// The trade structure should also be slightly different maybe similar to the following
/// pub struct {
/// protocol: Protocol
/// accounts: Accounts,
/// duration: i64,
/// timestamp: i64,
/// }
///
/// Accounts being all the accounts needed to execute the trade so this can be utilised on the exit
/// so we can build an instruction for batch execution instead of discretely executing each sell
/// which leads to a higher gas cost, more time to execute, more compute resources used and
/// inviobility of the trade.
///
/// Something to think about:
/// Maybe it's better to have a data structure we can pull the transactions from with a RWLOCK so a
/// particular thread only has access to the data to pull from while the others wait, maybe
/// SegQueue maybe 
///
/// NO: The best solution here is a data structure, the write thread holds the write until the
/// timeout or the max number of buys is reached buy the reader thread, then the reader thread can
/// send a signal to the writer thread to release the writer lock, and update the data structure,
/// then release it's own lock so the writer can write again.
///
/// We need a generic transaction worker so it can handle both types and reduce "complexity" 
