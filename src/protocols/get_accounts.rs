pub trait GetAccounts: Sized {
    fn get_accounts(accounts: &[String]) -> crate::error::Result<Self>;
}
