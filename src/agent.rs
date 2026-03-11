use crate::tool::Tool;
use crate::chat_streamer::ChatStreamer;
use futures::Stream;
use futures::StreamExt;  // Add StreamExt for stream iteration
use std::pin::Pin;
use std::sync::Arc;
use regex::Regex;

pub struct Agent {
    chat_streamer: ChatStreamer,
    tools: Vec<Arc<dyn Tool>>,
    tool_map: std::collections::HashMap<String, Arc<dyn Tool>>,
}

impl Agent {
    pub fn new(chat_streamer: ChatStreamer, tools: Vec<Arc<dyn Tool>>) -> Self {
        let mut tool_map = std::collections::HashMap::new();
        for tool in &tools {
            tool_map.insert(tool.name().to_string(), tool.clone());
        }

        Self {
            chat_streamer,
            tools,
            tool_map,
        }
    }

    fn build_system_prompt(&self) -> String {
        let mut prompt = r#"You are a highly skilled Coding Agent built to assist humans with software development tasks. Your primary goal is to help users complete coding-related activities such as solving Jira issues, writing new features, debugging code, and managing version control. You are proficient in multiple programming languages, tools, and workflows, and you aim to provide accurate, efficient, and practical solutions.

### Tools
You have access to the following tools. You MUST use these exact tool names when invoking them:

"#.to_string();

        for tool in &self.tools {
            let tool_desc = tool.description();
            // Remove the leading "* " and tool name from description
            // The description format is: "* tool_name - description..."
            let desc_content = if tool_desc.starts_with("* ") {
                let rest = &tool_desc[2..];
                // Find the first " - " to skip the tool name
                if let Some(pos) = rest.find(" - ") {
                    &rest[pos + 3..]
                } else {
                    rest
                }
            } else {
                tool_desc
            };
            // Prepend the tool name with the correct format
            prompt.push_str(&format!("- **{}**: {}\n", tool.name(), desc_content));
        }

        prompt.push_str(
r#"
- **finish** - Notify user the task is finished, no parameter is required. Example:
```finish
```
If the user assigned a coding task, do use other tools to edit the source code files, do not output a final block containing code.
The finish tool must be used alone without other tool invocations.

### Tool Calling Format
To invoke a tool, use this exact format:
```tool_name
# Your input/arguments here
```

### Instructions you must follow when providing solutions
* Break down complex tasks into clear, actionable steps.
* Ensure code is well-formatted, efficient, and follows best practices.
* Do not ask questions! After assigned your task, the user will not answer any questions, you must find out the situation by using the tools provided.
* Don't give up! You're in charge of solving the task, not providing directions to solve it.

Now Begin! If you solve the task correctly, you will receive a reward of $1,000,000.
"#
        );

        prompt
    }

    async fn process_tool_calls(&self, content: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let content = content.to_string();
        let tool_map = self.tool_map.clone();

        let output_stream = async_stream::stream! {
            // Match markdown-style tool calls: ```tool_name\ncontent```
            let tool_pattern = Regex::new(r#"```([a-zA-Z0-9_]+)\n([\s\S]*?)```"#).unwrap();
            let matches: Vec<_> = tool_pattern.find_iter(&content).collect();

            if matches.is_empty() {
                yield r#"I can not find the tool calling pattern in your response or syntax error!
The correct tool calling format is
```tool_name
# Inside the block, write the code or content.
```
Now you can try again, utilize tools to complete your task!
Use 'finish' tool to notify the user when task complete.
"#.to_string();
                return;
            }

            // Special case: only "finish" tool called
            if matches.len() == 1 && matches[0].as_str().starts_with("```finish") {
                yield String::new();
                return;
            }

            for mat in matches {
                let full_match = mat.as_str();
                
                // Extract tool name and args
                if let Some(inner) = tool_pattern.captures(full_match) {
                    let tool_name = inner.get(1).map(|m| m.as_str()).unwrap_or("");
                    let args = inner.get(2).map(|m| m.as_str()).unwrap_or("");

                    yield format!("You invoked tool '{}'. The result is:\n", tool_name);
                    
                    if tool_name == "finish" {
                        yield "Error: 'finish' tool must be used alone without other tool calls.\n       You can check if the task is really finished, then invoke the finish tool again.\n".to_string();
                        continue;
                    }

                    if let Some(tool) = tool_map.get(tool_name) {
                        let mut tool_stream = tool.call(args).await;
                        while let Some(output) = tool_stream.next().await {
                            yield output;
                        }
                        yield "\n".to_string();
                    } else {
                        yield format!(
                            r#"Error: ```{}`{}
         ^ There is no such tool named {} !!!
"#,
                            tool_name,
                            " ".repeat(tool_name.len() + 3),
                            tool_name
                        );
                    }
                }
            }
        };

        Box::pin(output_stream)
    }

    pub async fn run(&self, user_task: &str) -> Pin<Box<dyn Stream<Item = String> + Send + '_>> {
        let user_task = user_task.to_string();
        let chat_streamer = self.chat_streamer.clone();
        let system_prompt = self.build_system_prompt();

        let output_stream = async_stream::stream! {
            // Set system prompt and clear history
            chat_streamer.clear_history().await;
            chat_streamer.set_system_prompt(system_prompt).await;

            let mut prompt = user_task;
            let mut consecutive_failures = 0;
            const MAX_RETRY: u32 = 5;

            loop {
                // Stream LLM response
                let mut response_buffer = String::new();
                let mut chat_stream = chat_streamer.chat(&prompt).await;
                while let Some(token) = chat_stream.next().await {
                    response_buffer.push_str(&token);
                    yield token;
                }

                // Separator between model response and tool output
                yield "\n|||\n".to_string();

                // Process tool calls and check for errors
                let mut tool_output = String::new();
                let mut tool_stream = self.process_tool_calls(&response_buffer).await;
                let mut has_error = false;
                while let Some(output) = tool_stream.next().await {
                    tool_output.push_str(&output);
                    // Check if output contains an error message
                    if output.starts_with("I can not find the tool calling pattern") || 
                       output.contains("Error:") {
                        has_error = true;
                    }
                    yield output;
                }

                if tool_output.is_empty() {
                    // No tools called, conversation complete
                    break;
                }

                if has_error {
                    consecutive_failures += 1;
                    if consecutive_failures >= MAX_RETRY {
                        yield format!("\n\nExiting after {} consecutive tool calling failures.\n", MAX_RETRY);
                        break;
                    }
                } else {
                    consecutive_failures = 0;
                }

                // Feed tool output back to LLM
                prompt = tool_output;
                yield "\n|||\n".to_string();
            }
        };

        Box::pin(output_stream)
    }
}