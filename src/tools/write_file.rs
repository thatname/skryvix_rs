use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

pub struct WriteFileTool;

impl WriteFileTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WriteFileTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn name(&self) -> &str {
        "write_file"
    }

    fn description(&self) -> &str {
        r#"* write_file - Write content to a file. Example:
```write_file
path/to/file.txt
Content to write to the file.
Can be multiple lines.
```"#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let lines: Vec<&str> = args.lines().collect();
        
        let (path, content) = if lines.is_empty() {
            ("".to_string(), "".to_string())
        } else {
            let path = lines[0].trim().to_string();
            let content = lines[1..].join("\n");
            (path, content)
        };

        let result = if path.is_empty() {
            "Error: No file path provided\n".to_string()
        } else {
            match tokio::fs::write(&path, content).await {
                Ok(_) => format!("Successfully wrote to '{}'\n", path),
                Err(e) => format!("Error writing to {}: {}\n", path, e),
            }
        };

        Box::pin(async_stream::stream! {
            yield result;
        })
    }
}