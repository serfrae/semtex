use {
    solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta,
    super::Processable,
    crate::types::{Protocol, ProtocolAccounts},
};

impl Processable for (Protocol, EncodedConfirmedTransactionWithStatusMeta) {
    type Output = ProtocolAccounts;

    fn process(&self) -> Option<Self::Output> {
        unimplemented!();
    }
}
