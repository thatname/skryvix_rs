use futures::Stream;
use futures::StreamExt;
use reqwest::header;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use tokio::sync::Mutex;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MessageContent {
    Text {
        #[serde(default = "default_text_type")]
        type_: String,
        text: String,
    },
    Image {
        type_: String,
        source: ImageSource,
    },
}

fn default_text_type() -> String {
    "text".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageSource {
    #[serde(rename = "type")]
    pub type_: String,
    pub media_type: String,
    pub data: String,
}

/// Represents a chat message
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "role")]
#[serde(rename_all = "lowercase")]
enum ChatMessage {
    System { content: Vec<MessageContent> },
    User { content: Vec<MessageContent> },
    Assistant { content: Vec<MessageContent> },
}

impl From<ChatMessage> for serde_json::Value {
    fn from(msg: ChatMessage) -> Self {
        fn transform_content(content_vec: Vec<MessageContent>) -> Vec<serde_json::Value> {
            content_vec.into_iter().map(|content| {
                match content {
                    MessageContent::Text { type_, text } => {
                        serde_json::json!({ "type": type_, "text": text })
                    }
                    MessageContent::Image { type_, source } => {
                        serde_json::json!({ "type": type_, "source": source })
                    }
                }
            }).collect()
        }
        
        match msg {
            ChatMessage::System { content } => {
                serde_json::json!({"role": "system", "content": transform_content(content)})
            }
            ChatMessage::User { content } => {
                serde_json::json!({"role": "user", "content": transform_content(content)})
            }
            ChatMessage::Assistant { content } => {
                serde_json::json!({"role": "assistant", "content": transform_content(content)})
            }
        }
    }
}

impl ChatMessage {
    pub fn from_text(role: &str, text: &str) -> Self {
        let content = vec![MessageContent::Text {
            type_: "text".to_string(),
            text: text.to_string(),
        }];
        match role {
            "system" => ChatMessage::System { content },
            "user" => ChatMessage::User { content },
            "assistant" => ChatMessage::Assistant { content },
            _ => ChatMessage::User { content },
        }
    }

    pub fn from_image(role: &str, base64_image: &str, media_type: &str) -> Self {
        let content = vec![MessageContent::Image {
            type_: "image".to_string(),
            source: ImageSource {
                type_: "base64".to_string(),
                media_type: media_type.to_string(),
                data: base64_image.to_string(),
            },
        }];
        match role {
            "system" => ChatMessage::System { content },
            "user" => ChatMessage::User { content },
            "assistant" => ChatMessage::Assistant { content },
            _ => ChatMessage::User { content },
        }
    }

    pub fn from_mixed(role: &str, text: &str, base64_image: &str, media_type: &str) -> Self {
        let content = vec![
            MessageContent::Text {
                type_: "text".to_string(),
                text: text.to_string(),
            },
            MessageContent::Image {
                type_: "image".to_string(),
                source: ImageSource {
                    type_: "base64".to_string(),
                    media_type: media_type.to_string(),
                    data: base64_image.to_string(),
                },
            },
        ];
        match role {
            "system" => ChatMessage::System { content },
            "user" => ChatMessage::User { content },
            "assistant" => ChatMessage::Assistant { content },
            _ => ChatMessage::User { content },
        }
    }
}

/// Chat completion request
#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<serde_json::Value>,
    stream: bool,
}

/// SSE chunk from the API
#[derive(Debug, Deserialize)]
struct ChatCompletionChunk {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    delta: Delta,
}

#[derive(Debug, Deserialize)]
struct Delta {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Clone)]
pub struct ChatStreamer {
    client: Arc<reqwest::Client>,
    base_url: String,
    model: String,
    history: Arc<Mutex<Vec<ChatMessage>>>,
}

impl ChatStreamer {
    pub async fn new(base_url: String, api_key: String, model: String) -> anyhow::Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("Bearer {}", api_key))?,
        );
        headers.insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/json"),
        );

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .build()?;

        Ok(Self {
            client: Arc::new(client),
            base_url,
            model,
            history: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub async fn clear_history(&self) {
        self.history.lock().await.clear();
    }

    pub async fn set_system_prompt(&self, prompt: String) {
        let mut history = self.history.lock().await;
        let content = vec![MessageContent::Text {
            type_: "text".to_string(),
            text: prompt,
        }];
        history.push(ChatMessage::System { content });
    }

    pub async fn chat_with_messages(
        &self,
        messages: Vec<serde_json::Value>,
    ) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let model = self.model.clone();
        let client = self.client.clone();
        let base_url = self.base_url.clone();
        let history = self.history.clone();

        let output_stream = async_stream::stream! {
            // Add user message to history
            let mut history_guard = history.lock().await;
            
            // Parse the user message from the input messages
            if let Some(user_msg) = messages.last() {
                if user_msg["role"] == "user" {
                    // Convert to ChatMessage
                    if let Ok(content) = serde_json::from_value::<Vec<MessageContent>>(
                        user_msg["content"].clone()
                    ) {
                        history_guard.push(ChatMessage::User { content });
                    }
                }
            }
            drop(history_guard);

            // Build request from history
            let history_items = history.lock().await.clone();
            let api_messages: Vec<serde_json::Value> = history_items
                .into_iter()
                .map(|msg| msg.into())
                .collect();

            let request = ChatCompletionRequest {
                model: model.clone(),
                messages: api_messages,
                stream: true,
            };

            // Construct the API endpoint URL
            let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));

            // Make the streaming request
            let response = match client
                .post(&url)
                .json(&request)
                .send()
                .await
            {
                Ok(resp) => resp,
                Err(e) => {
                    yield format!("\nError making request: {:?}\n", e);
                    return;
                }
            };

            if !response.status().is_success() {
                let status = response.status();
                let error_text = match response.text().await {
                    Ok(text) => text,
                    Err(_) => format!("HTTP {:?}", status),
                };
                yield format!("\nAPI Error ({:?}): {:?}\n", status, error_text);
                return;
            }

            // Process the SSE stream
            let mut byte_stream = response.bytes_stream();
            let mut buffer = String::new();
            let mut full_response = String::new();

            while let Some(result) = byte_stream.next().await {
                match result {
                    Ok(chunk) => {
                        // Add chunk to buffer
                        match std::str::from_utf8(&chunk) {
                            Ok(text) => buffer.push_str(text),
                            Err(_) => continue, // Skip invalid UTF-8
                        }

                        // Process complete SSE lines
                        while let Some(newline_pos) = buffer.find('\n') {
                            let line = buffer.drain(..newline_pos + 1).collect::<String>();
                            let line = line.trim();

                            // Skip empty lines and comments
                            if line.is_empty() || line.starts_with(':') {
                                continue;
                            }

                            // Parse "data: " prefix
                            if let Some(data_start) = line.strip_prefix("data: ") {
                                let data = data_start.trim();

                                // Check for [DONE] marker
                                if data == "[DONE]" {
                                    continue;
                                }

                                // Parse JSON
                                if let Ok(chunk_data) = serde_json::from_str::<ChatCompletionChunk>(data) {
                                    // Extract content from choices
                                    for choice in &chunk_data.choices {
                                        if let Some(content) = &choice.delta.content {
                                            full_response.push_str(content);
                                            yield content.to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        yield format!("\nError reading stream: {:?}\n", e);
                        return;
                    }
                }
            }

            // Add assistant response to history
            if !full_response.is_empty() {
                let mut history_guard = history.lock().await;
                let content = vec![MessageContent::Text {
                    type_: "text".to_string(),
                    text: full_response,
                }];
                history_guard.push(ChatMessage::Assistant { content });
            }
        };

        Box::pin(output_stream)
    }

    pub async fn chat(&self, message: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let message = message.to_string();
        let model = self.model.clone();
        let client = self.client.clone();
        let base_url = self.base_url.clone();
        let history = self.history.clone();

        let output_stream = async_stream::stream! {
            // Split message by "|||" delimiter
            let parts: Vec<&str> = message.split("\n|||\n").collect();
            let mut is_user = true;

            for part in parts {
                if part.trim().is_empty() {
                    continue;
                }

                let mut history_guard = history.lock().await;
                let content = vec![MessageContent::Text {
                    type_: "text".to_string(),
                    text: part.to_string(),
                }];
                if is_user {
                    history_guard.push(ChatMessage::User { content });
                } else {
                    history_guard.push(ChatMessage::Assistant { content });
                }
                is_user = !is_user;
                drop(history_guard);
            }

            // Build request
            let history_items = history.lock().await.clone();
            let messages: Vec<serde_json::Value> = history_items
                .into_iter()
                .map(|msg| msg.into())
                .collect();

            let request = ChatCompletionRequest {
                model: model.clone(),
                messages,
                stream: true,
            };

            // Construct the API endpoint URL
            let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));

            // Make the streaming request
            let response = match client
                .post(&url)
                .json(&request)
                .send()
                .await
            {
                Ok(resp) => resp,
                Err(e) => {
                    yield format!("\nError making request: {:?}\n", e);
                    return;
                }
            };

            if !response.status().is_success() {
                let status = response.status();
                let error_text = match response.text().await {
                    Ok(text) => text,
                    Err(_) => format!("HTTP {:?}", status),
                };
                yield format!("\nAPI Error ({:?}): {:?}\n", status, error_text);
                return;
            }

            // Process the SSE stream
            let mut byte_stream = response.bytes_stream();
            let mut buffer = String::new();
            let mut full_response = String::new();

            while let Some(result) = byte_stream.next().await {
                match result {
                    Ok(chunk) => {
                        // Add chunk to buffer
                        match std::str::from_utf8(&chunk) {
                            Ok(text) => buffer.push_str(text),
                            Err(_) => continue, // Skip invalid UTF-8
                        }

                        // Process complete SSE lines
                        while let Some(newline_pos) = buffer.find('\n') {
                            let line = buffer.drain(..newline_pos + 1).collect::<String>();
                            let line = line.trim();

                            // Skip empty lines and comments
                            if line.is_empty() || line.starts_with(':') {
                                continue;
                            }

                            // Parse "data: " prefix
                            if let Some(data_start) = line.strip_prefix("data: ") {
                                let data = data_start.trim();

                                // Check for [DONE] marker
                                if data == "[DONE]" {
                                    continue;
                                }

                                // Parse JSON
                                if let Ok(chunk_data) = serde_json::from_str::<ChatCompletionChunk>(data) {
                                    // Extract content from choices
                                    for choice in &chunk_data.choices {
                                        if let Some(content) = &choice.delta.content {
                                            full_response.push_str(content);
                                            yield content.to_string();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        yield format!("\nError reading stream: {:?}\n", e);
                        return;
                    }
                }
            }

            // Add assistant response to history
            if !full_response.is_empty() {
                let mut history_guard = history.lock().await;
                let content = vec![MessageContent::Text {
                    type_: "text".to_string(),
                    text: full_response,
                }];
                history_guard.push(ChatMessage::Assistant { content });
            }
        };

        Box::pin(output_stream)
    }
}
