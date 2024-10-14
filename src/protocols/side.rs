#[derive(Clone, Debug, PartialEq)]
pub enum TradeSide {
    Buy,
    Sell,
}

pub trait Side {
    fn is_buy(&self) -> bool;

    fn is_sell(&self) -> bool;

    fn set_buy(&mut self);

    fn set_sell(&mut self);
}
