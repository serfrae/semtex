#[derive(Debug)]
pub struct FluxbeamAccounts {
    pub pool: Pubkey,
    pub mint_a: Pubkey,
    pub mint_b: Pubkey,
    pub token_a: Pubkey,
    pub token_b: Pubkey,
}

impl FluxbeamAccounts {
    pub const LOG_CREATE_IX_IDX: usize = 11;
    pub const LOG_CREATE_POOL_IDX: usize = 2;
    pub const LOG_CREATE_MINT_A_IDX: usize = 4;
    pub const LOG_CREATE_MINT_B_IDX: usize = 5;
    pub const LOG_CREATE_TOKEN_A_IDX: usize = 6;
    pub const LOG_CREATE_TOKEN_B_IDX: usize = 7;
}

impl GetAccounts for FluxbeamAccounts {
    fn get_accounts(accounts: &[String]) -> Result<FluxbeamAccounts> {
        Ok(Self {
            pool: Pubkey::from_str(&accounts[Self::LOG_CREATE_POOL_IDX])?,
            mint_a: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_A_IDX])?,
            mint_b: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_B_IDX])?,
            token_a: Pubkey::from_str(&accounts[Self::LOG_CREATE_TOKEN_A_IDX])?,
            token_b: Pubkey::from_str(&accounts[Self::LOG_CREATE_TOKEN_B_IDX])?,
        })
    }
}
