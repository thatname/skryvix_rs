use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use tokio::process::Command;

pub struct PythonTool;

impl PythonTool {
    pub fn new() -> Self {
        Self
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
        let args = args.to_string();
        
        // Create a Python script that captures all output
        let script = format!(
            r#"
import sys
from io import StringIO

# Capture stdout
old_stdout = sys.stdout
sys.stdout = captured_output = StringIO()

try:
    {}
finally:
    # Restore stdout and get captured output
    sys.stdout = old_stdout
    output = captured_output.getvalue()
    print(output, end='')
"#,
            args.replace('\n', "\n    ")
        );

        let mut cmd = Command::new("python");
        cmd.arg("-c").arg(&script);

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
            Err(e) => format!("Error executing Python: {}", e),
        };

        Box::pin(async_stream::stream! {
            if !output.is_empty() {
                yield output;
            }
        })
    }
}
