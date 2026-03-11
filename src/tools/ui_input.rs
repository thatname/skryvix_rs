use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use serde::Deserialize;
use std::pin::Pin;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
#[serde(rename_all = "snake_case")]
enum UiInteraction {
    MouseClick { x: i32, y: i32, button: String },
    MouseMove { x: i32, y: i32 },
    MouseDown { x: i32, y: i32, button: String },
    MouseUp { x: i32, y: i32, button: String },
    KeyPress { key: String },
    KeyDown { key: String },
    KeyUp { key: String },
}

pub struct UiInputTool;

impl UiInputTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for UiInputTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for UiInputTool {
    fn name(&self) -> &str {
        "ui_input"
    }

    fn description(&self) -> &str {
        r#"* ui_input - Interact with a subprocess main window (mouse/keyboard). Usage: ui_input <pid>
Interaction data passed as YAML in the next block. Supported actions:
- mouse_click (x, y, button)
- mouse_move (x, y)
- mouse_down (x, y, button)
- mouse_up (x, y, button)
- key_press (key)
- key_down (key)
- key_up (key)

Example:
```ui_input
12345
---
type: mouse_click
x: 100
y: 200
button: left
---
type: key_press
key: Enter
```"#
    }

    async fn call(&self, args: &str) -> Pin<Box<dyn Stream<Item = String> + Send>> {
        let args_owned = args.to_string();

        #[cfg(windows)]
        let output = {
            let lines: Vec<&str> = args_owned.lines().collect();
            if lines.is_empty() {
                "Error: No arguments provided".to_string()
            } else {
                let pid_str = lines[0].trim();
                let pid: u32 = match pid_str.parse() {
                    Ok(p) => p,
                    Err(_) => {
                        let error_msg = format!("Error: Invalid PID: {}", pid_str);
                        return Box::pin(async_stream::stream! {
                            yield error_msg;
                        })
                    }
                };

                let yaml_content = if lines.len() > 1 {
                    lines[1..].join("\n")
                } else {
                    String::new()
                };

                Self::process_interactions(pid, &yaml_content)
            }
        };

        #[cfg(not(windows))]
        let output = "Error: ui_input is only supported on Windows".to_string();

        Box::pin(async_stream::stream! {
            yield output;
        })
    }
}

#[cfg(windows)]
impl UiInputTool {
    fn process_interactions(_pid: u32, yaml_content: &str) -> String {
        let mut results = Vec::new();
        let documents: Vec<&str> = yaml_content.split("---").collect();

        for doc in documents {
            let doc = doc.trim();
            if doc.is_empty() {
                continue;
            }

            match serde_yaml::from_str::<UiInteraction>(doc) {
                Ok(interaction) => {
                    let result = match interaction {
                        UiInteraction::MouseClick { x, y, button } => {
                            Self::mouse_click(x, y, &button)
                        }
                        UiInteraction::MouseMove { x, y } => Self::mouse_move(x, y),
                        UiInteraction::MouseDown { x, y, button } => {
                            Self::mouse_down(x, y, &button)
                        }
                        UiInteraction::MouseUp { x, y, button } => {
                            Self::mouse_up(x, y, &button)
                        }
                        UiInteraction::KeyPress { key } => Self::key_press(&key),
                        UiInteraction::KeyDown { key } => Self::key_down(&key),
                        UiInteraction::KeyUp { key } => Self::key_up(&key),
                    };
                    results.push(result);
                }
                Err(e) => {
                    results.push(format!("Error parsing YAML: {}", e));
                }
            }
        }

        if results.is_empty() {
            "No valid interactions provided".to_string()
        } else {
            results.join("\n")
        }
    }

    fn mouse_click(x: i32, y: i32, button: &str) -> String {
        let down_result = Self::mouse_down(x, y, button);
        let up_result = Self::mouse_up(x, y, button);
        format!("{}\n{}", down_result, up_result)
    }

    fn mouse_move(x: i32, y: i32) -> String {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE, MOUSEINPUT,
        };

        unsafe {
            let mut input = INPUT::default();
            input.r#type = windows::Win32::UI::Input::KeyboardAndMouse::INPUT_MOUSE;

            let mut mouse_input = MOUSEINPUT::default();
            mouse_input.dx = x;
            mouse_input.dy = y;
            mouse_input.dwFlags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;

            input.Anonymous = INPUT_0 { mi: mouse_input };

            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 {
                "Mouse moved to ({}, {})".to_string()
            } else {
                "Failed to move mouse".to_string()
            }
        }
    }

    fn mouse_down(x: i32, y: i32, button: &str) -> String {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
            MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEINPUT,
        };

        unsafe {
            let mut input = INPUT::default();
            input.r#type = windows::Win32::UI::Input::KeyboardAndMouse::INPUT_MOUSE;

            let mut mouse_input = MOUSEINPUT::default();
            mouse_input.dx = x;
            mouse_input.dy = y;
            mouse_input.dwFlags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;

            match button.to_lowercase().as_str() {
                "left" => mouse_input.dwFlags |= MOUSEEVENTF_LEFTDOWN,
                "right" => mouse_input.dwFlags |= MOUSEEVENTF_RIGHTDOWN,
                "middle" => mouse_input.dwFlags |= MOUSEEVENTF_MIDDLEDOWN,
                _ => return format!("Unknown mouse button: {}", button),
            }

            input.Anonymous = INPUT_0 { mi: mouse_input };

            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 {
                format!("Mouse {} down at ({}, {})", button, x, y)
            } else {
                "Failed to press mouse button".to_string()
            }
        }
    }

    fn mouse_up(x: i32, y: i32, button: &str) -> String {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTUP,
            MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTUP, MOUSEINPUT,
        };

        unsafe {
            let mut input = INPUT::default();
            input.r#type = windows::Win32::UI::Input::KeyboardAndMouse::INPUT_MOUSE;

            let mut mouse_input = MOUSEINPUT::default();
            mouse_input.dx = x;
            mouse_input.dy = y;
            mouse_input.dwFlags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE;

            match button.to_lowercase().as_str() {
                "left" => mouse_input.dwFlags |= MOUSEEVENTF_LEFTUP,
                "right" => mouse_input.dwFlags |= MOUSEEVENTF_RIGHTUP,
                "middle" => mouse_input.dwFlags |= MOUSEEVENTF_MIDDLEUP,
                _ => return format!("Unknown mouse button: {}", button),
            }

            input.Anonymous = INPUT_0 { mi: mouse_input };

            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 {
                format!("Mouse {} up at ({}, {})", button, x, y)
            } else {
                "Failed to release mouse button".to_string()
            }
        }
    }

    fn key_press(key: &str) -> String {
        let down_result = Self::key_down(key);
        let up_result = Self::key_up(key);
        format!("{}\n{}", down_result, up_result)
    }

    fn key_down(key: &str) -> String {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, KEYBDINPUT, VIRTUAL_KEY, KEYBD_EVENT_FLAGS,
        };

        let vk_code = Self::parse_virtual_key(key);

        unsafe {
            let mut input = INPUT::default();
            input.r#type = windows::Win32::UI::Input::KeyboardAndMouse::INPUT_KEYBOARD;

            let mut keyboard_input = KEYBDINPUT::default();
            keyboard_input.wVk = VIRTUAL_KEY(vk_code);
            keyboard_input.dwFlags = KEYBD_EVENT_FLAGS(0);

            input.Anonymous = INPUT_0 { ki: keyboard_input };

            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 {
                format!("Key down: {}", key)
            } else {
                format!("Failed to press key: {}", key)
            }
        }
    }

    fn key_up(key: &str) -> String {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, KEYEVENTF_KEYUP, KEYBDINPUT, VIRTUAL_KEY,
        };

        let vk_code = Self::parse_virtual_key(key);

        unsafe {
            let mut input = INPUT::default();
            input.r#type = windows::Win32::UI::Input::KeyboardAndMouse::INPUT_KEYBOARD;

            let mut keyboard_input = KEYBDINPUT::default();
            keyboard_input.wVk = VIRTUAL_KEY(vk_code);
            keyboard_input.dwFlags = KEYEVENTF_KEYUP;

            input.Anonymous = INPUT_0 { ki: keyboard_input };

            if SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 {
                format!("Key up: {}", key)
            } else {
                format!("Failed to release key: {}", key)
            }
        }
    }

    fn parse_virtual_key(key: &str) -> u16 {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            VK_RETURN, VK_SPACE, VK_TAB, VK_ESCAPE, VK_BACK, VK_DELETE,
            VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_F1, VK_F2, VK_F3,
            VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_F10, VK_F11, VK_F12,
        };

        match key.to_lowercase().as_str() {
            "enter" | "return" => VK_RETURN.0,
            "space" => VK_SPACE.0,
            "tab" => VK_TAB.0,
            "escape" | "esc" => VK_ESCAPE.0,
            "backspace" | "back" => VK_BACK.0,
            "delete" | "del" => VK_DELETE.0,
            "left" => VK_LEFT.0,
            "right" => VK_RIGHT.0,
            "up" => VK_UP.0,
            "down" => VK_DOWN.0,
            "f1" => VK_F1.0,
            "f2" => VK_F2.0,
            "f3" => VK_F3.0,
            "f4" => VK_F4.0,
            "f5" => VK_F5.0,
            "f6" => VK_F6.0,
            "f7" => VK_F7.0,
            "f8" => VK_F8.0,
            "f9" => VK_F9.0,
            "f10" => VK_F10.0,
            "f11" => VK_F11.0,
            "f12" => VK_F12.0,
            _ if key.len() == 1 => {
                // Single character
                let c = key.chars().next().unwrap().to_ascii_uppercase();
                c as u16
            }
            _ => 0, // Unknown key
        }
    }
}