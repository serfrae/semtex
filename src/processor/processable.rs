pub trait Processable: Send + 'static {
    type Output: Send;
    fn process(&self) -> Option<Self::Output>;
}
