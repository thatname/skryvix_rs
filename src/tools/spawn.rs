use crate::subprocess_manager::SubprocessManager;
use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use std::sync::Arc;

pub struct SpawnTool {
    manager: Arc<SubprocessManager>,
}

impl SpawnTool {
    pub fn new(manager: Arc<SubprocessManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for SpawnTool {
    fn name(&self) -> &str {
        "spawn"
    }

    fn description(&self) -> &str {
        r#"* spawn - Spawn a subprocess and return its PID. Usage: spawn <command> [args...]
Example:
```spawn
notepad.exe
```
```spawn
python script.py arg1 arg2
```
Returns the PID of the spawned process."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args = args.to_string();
        let manager = self.manager.clone();

        let output = async move {
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.is_empty() {
                return "Error: No command provided".to_string();
            }

            let command = parts[0];
            let args: Vec<String> = parts[1..].iter().map(|s| s.to_string()).collect();

            match manager.spawn(command, &args).await {
                Ok(pid) => format!("Spawned process with PID: {}", pid),
                Err(e) => format!("Error spawning process: {}", e),
            }
        };

        Box::pin(async_stream::stream! {
            yield output.await;
        })
    }
}