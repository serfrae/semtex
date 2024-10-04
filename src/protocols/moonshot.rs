#[derive(Debug)]
pub struct MoonshotAccounts {
    pub curve: Pubkey,
    pub mint: Pubkey,
    pub curve_ata: Pubkey,
    pub config: Pubkey,
}

impl MoonshotAccounts {
    pub const LOG_CREATE_IX_IDX: usize = 1;
    pub const LOG_CREATE_CURVE_IDX: usize = 2;
    pub const LOG_CREATE_MINT_IDX: usize = 3;
    pub const LOG_CREATE_CURVE_ATA_IDX: usize = 4;
    pub const LOG_CREATE_CONFIG_IDX: usize = 7;
}

impl GetAccounts for MoonshotAccounts {
    fn get_accounts(accounts: &[String]) -> Result<MoonshotAccounts> {
        Ok(Self {
            curve: Pubkey::from_str(&accounts[Self::LOG_CREATE_CURVE_IDX])?,
            mint: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_IDX])?,
            curve_ata: Pubkey::from_str(&accounts[Self::LOG_CREATE_CURVE_ATA_IDX])?,
            config: Pubkey::from_str(&accounts[Self::LOG_CREATE_CONFIG_IDX])?,
        })
    }
}
