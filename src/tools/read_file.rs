use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

pub struct ReadFileTool;

impl ReadFileTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ReadFileTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for ReadFileTool {
    fn name(&self) -> &str {
        "read_file"
    }

    fn description(&self) -> &str {
        r#"* read_file - Reads one or more files. Example:
```read_file
path/to/file1.txt
path/to/file2.txt
```
The content of the files will be shown to you in the last message."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let paths: Vec<String> = args.lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let mut results = Vec::new();
        for path in paths {
            match tokio::fs::read_to_string(&path).await {
                Ok(content) => {
                    results.push(format!("Contents of '{}'\n{}\n", path, content));
                }
                Err(e) => {
                    results.push(format!("Error reading {}: {}\n", path, e));
                }
            }
        }

        Box::pin(async_stream::stream! {
            for result in results {
                yield result;
            }
        })
    }
}