use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use tokio::process::Command;

pub struct CmdTool;

impl CmdTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CmdTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for CmdTool {
    fn name(&self) -> &str {
        if cfg!(windows) {
            "cmd"
        } else {
            "bash"
        }
    }

    fn description(&self) -> &str {
        if cfg!(windows) {
            r#"* cmd - Windows command prompt. Example:
```cmd
dir
git add -A
git commit -m "feat: add new feature"
```
Response of this tool will include all the file names inside current directory, followed by the git commit result."#
        } else {
            r#"* bash - Unix shell. Example:
```bash
ls
git add -A
git commit -m "feat: add new feature"
```
Response of this tool will include all the file names inside current directory, followed by the git commit result."#
        }
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args = args.to_string();
        let (shell, shell_arg) = if cfg!(windows) {
            ("cmd", Some("/C"))
        } else {
            ("bash", Some("-c"))
        };

        let mut cmd = Command::new(shell);
        if let Some(arg) = shell_arg {
            cmd.arg(arg);
        }
        cmd.arg(&args);

        let result = cmd.output().await;
        
        let output = match result {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                if !stdout.is_empty() && !stderr.is_empty() {
                    format!("{}\n{}", stdout, stderr)
                } else if !stdout.is_empty() {
                    stdout
                } else if !stderr.is_empty() {
                    stderr
                } else {
                    String::new()
                }
            }
            Err(e) => format!("Error executing command: {}", e),
        };

        Box::pin(async_stream::stream! {
            if !output.is_empty() {
                yield output;
            }
        })
    }
}