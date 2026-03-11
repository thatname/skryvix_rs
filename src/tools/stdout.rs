use crate::subprocess_manager::SubprocessManager;
use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};

pub struct StdoutTool {
    manager: Arc<SubprocessManager>,
}

impl StdoutTool {
    pub fn new(manager: Arc<SubprocessManager>) -> Self {
        Self { manager }
    }
}

#[async_trait]
impl Tool for StdoutTool {
    fn name(&self) -> &str {
        "stdout"
    }

    fn description(&self) -> &str {
        r#"* stdout - Capture stdout and stderr from a subprocess. Usage: stdout <pid>
Example:
```stdout
12345
```
Captures and returns all output from the subprocess with PID 12345."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args = args.to_string();
        let manager = self.manager.clone();

        let output_stream = async_stream::stream! {
            let args = args.trim();
            if args.is_empty() {
                yield "Error: No PID provided".to_string();
                return;
            }

            let pid: u32 = match args.parse() {
                Ok(p) => p,
                Err(_) => {
                    yield format!("Error: Invalid PID: {}", args);
                    return;
                }
            };

            // Try to get the subprocess and capture its output
            if let Some(mut subprocess) = manager.get(pid).await {
                let stdout = subprocess.take_stdout();
                let stderr = subprocess.take_stderr();

                if let Some(stdout) = stdout {
                    let reader = BufReader::new(stdout);
                    let mut lines = reader.lines();
                    
                    while let Ok(Some(line)) = lines.next_line().await {
                        yield line;
                    }
                }

                if let Some(stderr) = stderr {
                    let reader = BufReader::new(stderr);
                    let mut lines = reader.lines();
                    
                    while let Ok(Some(line)) = lines.next_line().await {
                        yield format!("STDERR: {}", line);
                    }
                }
            } else {
                yield format!("Error: Process with PID {} not found", pid);
            }
        };

        Box::pin(output_stream)
    }
}