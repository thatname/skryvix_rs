use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use regex::Regex;

pub struct EditFileTool;

impl EditFileTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for EditFileTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for EditFileTool {
    fn name(&self) -> &str {
        "edit_file"
    }

    fn description(&self) -> &str {
        r#"* edit_file - A tool for making precise content replacements in files using SEARCH/REPLACE blocks. Example:
```edit_file
path/to/file.txt
<<<<<<< SEARCH
old text
=======
new text
>>>>>>> REPLACE
```"#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let lines: Vec<&str> = args.lines().collect();
        
        if lines.is_empty() {
            let result = "Error: Empty input\n".to_string();
            return Box::pin(async_stream::stream! { yield result; });
        }

        let file_path = lines[0].trim();
        if file_path.is_empty() {
            let result = "Error: No file path provided\n".to_string();
            return Box::pin(async_stream::stream! { yield result; });
        }

        // Read file content
        let mut content = match tokio::fs::read_to_string(file_path).await {
            Ok(c) => c,
            Err(e) => {
                let result = format!("Error reading file {}: {}\n", file_path, e);
                return Box::pin(async_stream::stream! { yield result; });
            }
        };

        // Parse SEARCH/REPLACE blocks
        let mut total_replacements = 0;
        let mut current_idx = 1;
        let search_marker = "<<<<<<< SEARCH";
        let separator_marker = "=======";
        let replace_marker = ">>>>>>> REPLACE";

        while current_idx < lines.len() {
            // Find SEARCH marker
            while current_idx < lines.len() && !lines[current_idx].contains(search_marker) {
                current_idx += 1;
            }
            
            if current_idx >= lines.len() {
                break;
            }

            current_idx += 1; // Skip SEARCH marker
            
            // Collect search content
            let mut search_lines = Vec::new();
            while current_idx < lines.len() && !lines[current_idx].contains(separator_marker) {
                search_lines.push(lines[current_idx]);
                current_idx += 1;
            }
            
            if current_idx >= lines.len() {
                break; // Unclosed block
            }

            current_idx += 1; // Skip separator

            // Collect replace content
            let mut replace_lines = Vec::new();
            while current_idx < lines.len() && !lines[current_idx].contains(replace_marker) {
                replace_lines.push(lines[current_idx]);
                current_idx += 1;
            }

            if current_idx >= lines.len() {
                break; // Unclosed block
            }

            current_idx += 1; // Skip REPLACE marker

            // Perform replacement
            let search_text = search_lines.join("\n");
            let replace_text = replace_lines.join("\n");

            let escaped_search = regex::escape(&search_text);
            let pattern = escaped_search.replace(r"\n", r"\r?\n");
            
            if let Ok(re) = Regex::new(&pattern) {
                let new_content = re.replace_all(&content, replace_text).to_string();
                if new_content != content {
                    content = new_content;
                    total_replacements += 1;
                }
            }
        }

        // Write back if any changes were made
        let result = if total_replacements > 0 {
            match tokio::fs::write(file_path, content).await {
                Ok(_) => format!("Made {} replacement(s) in '{}'\n", total_replacements, file_path),
                Err(e) => format!("Error writing to file {}: {}\n", file_path, e),
            }
        } else {
            "No replacements were made (search text not found)\n".to_string()
        };

        Box::pin(async_stream::stream! {
            yield result;
        })
    }
}