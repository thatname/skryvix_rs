use crate::subprocess_manager::SubprocessManager;
use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use std::sync::Arc;

pub struct KillTool {
    manager: Arc<SubprocessManager>,
}

impl KillTool {
    pub fn new(manager: Arc<SubprocessManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for KillTool {
    fn name(&self) -> &str {
        "kill"
    }

    fn description(&self) -> &str {
        r#"* kill - Kill a subprocess by PID. Usage: kill <pid>
Example:
```kill
12345
```
Kills the subprocess with PID 12345."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args = args.to_string();
        let manager = self.manager.clone();

        let output = async move {
            let args = args.trim();
            if args.is_empty() {
                return "Error: No PID provided".to_string();
            }

            let pid: u32 = match args.parse() {
                Ok(p) => p,
                Err(_) => return format!("Error: Invalid PID: {}", args),
            };

            match manager.kill(pid).await {
                Ok(_) => format!("Killed process with PID {}", pid),
                Err(e) => format!("Error killing process: {}", e),
            }
        };

        Box::pin(async_stream::stream! {
            yield output.await;
        })
    }
}