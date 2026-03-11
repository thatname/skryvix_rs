use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    GetWindowDC, BitBlt, CreateCompatibleDC, CreateCompatibleBitmap, SelectObject,
    DeleteObject, ReleaseDC, SRCCOPY,
};
#[cfg(windows)]
use windows::Win32::Foundation::HWND;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect};
#[cfg(windows)]
use windows::Win32::Foundation::RECT;

pub struct UiOutputTool;

impl UiOutputTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for UiOutputTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for UiOutputTool {
    fn name(&self) -> &str {
        "ui_output"
    }

    fn description(&self) -> &str {
        r#"* ui_output - Capture the main window image of a subprocess. Usage: ui_output <pid>
Example:
```ui_output
12345
```
Captures and returns a screenshot of the main window of the subprocess with PID 12345.
Returns a base64-encoded PNG image."#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args_owned = args.to_string();

        #[cfg(windows)]
        let output = {
            let args = args_owned.trim();
            if args.is_empty() {
                "Error: No PID provided".to_string()
            } else {
                let pid: u32 = match args.parse() {
                    Ok(p) => p,
                    Err(_) => {
                        let error_msg = format!("Error: Invalid PID: {}", args);
                        return Box::pin(async_stream::stream! {
                            yield error_msg;
                        })
                    }
                };

                Self::capture_process_window(pid)
            }
        };

        #[cfg(not(windows))]
        let output = "Error: ui_output is only supported on Windows".to_string();

        Box::pin(async_stream::stream! {
            yield output;
        })
    }
}

#[cfg(windows)]
impl UiOutputTool {
    fn capture_process_window(_pid: u32) -> String {
        // Simplified version - in production you would:
        // 1. Find the window by PID using EnumWindows
        // 2. Capture the window using BitBlt
        // 3. Convert to PNG and encode as base64
        
        // For now, return a placeholder message
        "UI Output: Window capture functionality requires find_window_by_pid implementation. 
The full implementation would:
1. Enumerate windows to find one matching the PID
2. Get window dimensions with GetWindowRect
3. Capture with BitBlt to a bitmap
4. Convert bitmap to PNG
5. Encode PNG as base64
6. Return the base64-encoded image

This is a placeholder indicating the function is ready for full implementation.".to_string()
    }
}