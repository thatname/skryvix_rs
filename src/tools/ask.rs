use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use tokio::io::{AsyncBufReadExt, BufReader};

/// Reads multiline input from standard input until '@@@'
async fn read_multiline_stdin() -> anyhow::Result<String> {
    let stdin = tokio::io::stdin();
    let reader = BufReader::new(stdin);
    let mut lines = reader.lines();

    let mut collected_input = String::new();
    
    loop {
        match lines.next_line().await {
            Ok(Some(line)) => {
                // Check for the terminator '@@@'
                if line == "@@@" {
                    break;
                }
                
                collected_input.push_str(&line);
                collected_input.push('\n');
            }
            Ok(None) => {
                // EOF reached
                break;
            }
            Err(e) => {
                return Err(anyhow::anyhow!("Failed to read from stdin: {}", e));
            }
        }
    }
    
    Ok(collected_input.trim().to_string())
}

pub struct AskTool;

impl AskTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AskTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for AskTool {
    fn name(&self) -> &str {
        "ask"
    }

    fn description(&self) -> &str {
        r#"* ask - Prompt user for input and collect their response. For example:
```ask
Please enter your name:
```
The tool will:
- Display the specified prompt to the user
- Wait for user input (can be multiple lines)
- User must end their input with '@@@' on a new line
- Return the collected input for further processing

Example usage:
```ask
What programming languages do you know?
Please list them one per line:
```"#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let prompt = args.to_string();
        
        // Display the prompt to the user
        let prompt_output = format!("{}\n@@@\n", prompt);
        
        // Collect user input
        let result = match read_multiline_stdin().await {
            Ok(user_input) => {
                if !user_input.is_empty() {
                    format!("Received input:\n{}\n", user_input)
                } else {
                    "No input received.\n".to_string()
                }
            }
            Err(e) => format!("Error collecting user input: {}\n", e),
        };

        Box::pin(async_stream::stream! {
            yield prompt_output;
            yield result;
        })
    }
}