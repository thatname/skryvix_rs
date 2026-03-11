use crate::subprocess_manager::SubprocessManager;
use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use std::sync::Arc;

pub struct StdinTool {
    manager: Arc<SubprocessManager>,
}

impl StdinTool {
    pub fn new(manager: Arc<SubprocessManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for StdinTool {
    fn name(&self) -> &str {
        "stdin"
    }

    fn description(&self) -> &str {
        r#"* stdin - Send input to a subprocess via stdin. Usage: stdin <pid> <message>
Example:
```stdin
12345
Hello, world!
```
Sends "Hello, world!" to the subprocess with PID 12345."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args = args.to_string();
        let manager = self.manager.clone();

        let output = async move {
            let lines: Vec<&str> = args.lines().collect();
            if lines.is_empty() {
                return "Error: No arguments provided".to_string();
            }

            let pid_str = lines[0].trim();
            let message = if lines.len() > 1 {
                lines[1..].join("\n")
            } else {
                String::new()
            };

            let pid: u32 = match pid_str.parse() {
                Ok(p) => p,
                Err(_) => return format!("Error: Invalid PID: {}", pid_str),
            };

            match manager.write_stdin(pid, message.as_bytes()).await {
                Ok(_) => format!("Sent input to process PID {}", pid),
                Err(e) => format!("Error writing to stdin: {}", e),
            }
        };

        Box::pin(async_stream::stream! {
            yield output.await;
        })
    }
}