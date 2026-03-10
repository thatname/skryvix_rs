use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use tokio::process::{Command, ChildStdin, ChildStdout};
use tokio::io::{AsyncWriteExt, AsyncBufReadExt, BufReader};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct PythonTool {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    stdout: Arc<Mutex<Option<BufReader<ChildStdout>>>>,
}

impl PythonTool {
    pub fn new() -> Self {
        Self {
            stdin: Arc::new(Mutex::new(None)),
            stdout: Arc::new(Mutex::new(None)),
        }
    }

    async fn ensure_initialized(&self) -> anyhow::Result<()> {
        let mut stdin_guard = self.stdin.lock().await;
        if stdin_guard.is_some() {
            return Ok(());
        }

        // Start Python in interactive mode
        let mut child = Command::new("python")
            .arg("-i")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;

        let stdin = child.stdin.take()
            .ok_or_else(|| anyhow::anyhow!("Failed to get stdin"))?;
        let stdout = child.stdout.take()
            .ok_or_else(|| anyhow::anyhow!("Failed to get stdout"))?;

        *self.stdout.lock().await = Some(BufReader::new(stdout));
        *stdin_guard = Some(stdin);

        // Wait for initial prompt
        self.read_until_prompt().await?;

        Ok(())
    }

    async fn read_until_prompt(&self) -> anyhow::Result<String> {
        let mut stdout_guard = self.stdout.lock().await;
        if let Some(stdout) = stdout_guard.as_mut() {
            let mut output = String::new();
            let mut line = String::new();
            
            while stdout.read_line(&mut line).await? != 0 {
                let line_clone = line.clone();
                output.push_str(&line_clone);
                
                // Check for Python prompts
                if line_clone.contains(">>> ") || line_clone.contains("... ") {
                    break;
                }
                line.clear();
            }
            
            // Remove the prompt from output
            if let Some(pos) = output.rfind(">>> ").or_else(|| output.rfind("... ")) {
                output.truncate(pos);
            }
            
            Ok(output)
        } else {
            Err(anyhow::anyhow!("Stdout not initialized"))
        }
    }

    async fn send_command(&self, cmd: &str) -> anyhow::Result<()> {
        let mut stdin_guard = self.stdin.lock().await;
        if let Some(stdin) = stdin_guard.as_mut() {
            let processed_cmd = cmd.replace("\n\n", "\n");
            stdin.write_all(processed_cmd.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await?;
            Ok(())
        } else {
            Err(anyhow::anyhow!("Stdin not initialized"))
        }
    }
}

impl Default for PythonTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for PythonTool {
    fn name(&self) -> &str {
        "python"
    }

    fn description(&self) -> &str {
        r#"* python - Python Interactive Shell. Example:
```python
x = 1 + 1
print(x)
import math
print(math.pi)
[i * 2 for i in range(5)]
```
This tool provides an interactive Python shell for executing Python code and expressions."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        // Ensure python process is running
        let init_result = self.ensure_initialized().await;
        if init_result.is_err() {
            let error = format!("Error initializing Python: {:?}\n", init_result.err());
            return Box::pin(async_stream::stream! { yield error; });
        }

        // Send command
        let send_result = self.send_command(args).await;
        if send_result.is_err() {
            let error = format!("Error sending command: {:?}\n", send_result.err());
            return Box::pin(async_stream::stream! { yield error; });
        }

        // Read output
        match self.read_until_prompt().await {
            Ok(output) => {
                let result = if !output.trim().is_empty() { output } else { String::new() };
                Box::pin(async_stream::stream! {
                    if !result.is_empty() {
                        yield result;
                    }
                })
            }
            Err(e) => {
                let error = format!("Error reading output: {}\n", e);
                Box::pin(async_stream::stream! { yield error; })
            }
        }
    }
}