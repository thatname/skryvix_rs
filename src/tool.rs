use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

/// Trait that all tools must implement
#[async_trait]
pub trait Tool: Send + Sync {
    /// Returns the tool's name
    fn name(&self) -> &str;

    /// Returns the tool's description
    fn description(&self) -> &str;

    /// Executes the tool with the given arguments
    /// Returns a stream of strings representing the tool's output
    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>>;
}