pub struct SubscriptionConfig<T>
where
    T: crate::ws::Subscribable,
    T::Output: Send + 'static,
{
    pub rpc_url: String,
    pub api_key: String,
    pub account: String,
    pub tx: crossbeam_channel::Sender<T::Output>,
}

impl<T> SubscriptionConfig<T>
where
    T: crate::ws::Subscribable,
    T::Output: Send + 'static,
{
    pub fn get_ws_url(&self) -> String {
        if !self.api_key.is_empty() {
            format!("wss://{}/?api-key={}", self.rpc_url, self.api_key)
        } else {
            format!("wss://{}/", self.rpc_url)
        }
    }

    pub fn get_url(&self) -> String {
        if !self.api_key.is_empty() {
            format!("https://{}/?api-key={}", self.rpc_url, self.api_key)
        } else {
            format!("https://{}/", self.rpc_url)
        }
    }
}
