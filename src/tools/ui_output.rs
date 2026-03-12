use crate::tool::Tool;
use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;

#[cfg(windows)]
use windows::Win32::Foundation::{HWND, BOOL, LPARAM, RECT};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible, GetWindowTextW};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{GetWindowDC, SRCCOPY};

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
    #[allow(non_snake_case)]
    unsafe extern "system" fn enum_windows_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        struct FindWindowContext {
            target_pid: u32,
            found_hwnd: Option<HWND>,
        }
        
        let context = &mut *(lparam.0 as *mut FindWindowContext);
        
        // Check if window is visible
        if IsWindowVisible(hwnd).as_bool() {
            // Get window process ID
            use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            
            if pid == context.target_pid {
                // Get window title to ensure we're getting the main window
                let mut title: [u16; 512] = [0; 512];
                GetWindowTextW(hwnd, &mut title);
                let title_len = title.iter().position(|&c| c == 0).unwrap_or(0);
                
                // Prefer windows with titles (main windows typically have titles)
                if title_len > 0 {
                    context.found_hwnd = Some(hwnd);
                    return BOOL::from(false); // Stop enumeration
                }
            }
        }
        
        BOOL::from(true) // Continue enumeration
    }

    fn find_window_by_pid(pid: u32) -> Option<HWND> {
        use windows::Win32::UI::WindowsAndMessaging::EnumWindows;
        use windows::Win32::Foundation::LPARAM;
        
        struct FindWindowContext {
            #[allow(dead_code)]
            target_pid: u32,
            found_hwnd: Option<HWND>,
        }
        
        let mut context = FindWindowContext {
            target_pid: pid,
            found_hwnd: None,
        };
        
        unsafe {
            let _ = EnumWindows(
                Some(Self::enum_windows_callback),
                LPARAM(&mut context as *mut _ as isize),
            );
        }
        
        context.found_hwnd
    }

    fn capture_process_window(pid: u32) -> String {
        use windows::Win32::Graphics::Gdi::{
            CreateCompatibleDC, CreateCompatibleBitmap, SelectObject, BitBlt,
            GetDIBits, DeleteObject, DeleteDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
            BI_RGB, DIB_RGB_COLORS,
        };
        use image::{ImageBuffer, Rgba};
        use std::io::Cursor;
        use base64::Engine;
        
        // Find the window
        let hwnd = match Self::find_window_by_pid(pid) {
            Some(hwnd) => hwnd,
            None => return format!("Error: No visible window found for PID {}", pid),
        };
        
        // Get window dimensions
        let mut rect = RECT::default();
        unsafe {
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return format!("Error: Failed to get window rectangle for PID {}", pid);
            }
        }
        
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        
        if width <= 0 || height <= 0 {
            return format!("Error: Invalid window dimensions ({}x{}) for PID {}", width, height, pid);
        }
        
        unsafe {
            // Get device context for the window
            let window_dc = GetWindowDC(hwnd);
            if window_dc.is_invalid() {
                return format!("Error: Failed to get window DC for PID {}", pid);
            }
            
            // Create memory device context
            let mem_dc = CreateCompatibleDC(window_dc);
            if mem_dc.is_invalid() {
                ReleaseDC(hwnd, window_dc);
                return format!("Error: Failed to create compatible DC for PID {}", pid);
            }
            
            // Create compatible bitmap
            let h_bitmap = CreateCompatibleBitmap(window_dc, width, height);
            if h_bitmap.is_invalid() {
                DeleteDC(mem_dc);
                ReleaseDC(hwnd, window_dc);
                return format!("Error: Failed to create compatible bitmap for PID {}", pid);
            }
            
            // Select bitmap into memory DC
            let old_bitmap = SelectObject(mem_dc, h_bitmap);
            
            // Perform BitBlt (copy window to bitmap)
            let result = BitBlt(mem_dc, 0, 0, width, height, window_dc, 0, 0, SRCCOPY);
            
            let capture_result = if result.is_ok() {
                // Get bitmap data
                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height, // Negative for top-down DIB
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [Default::default()],
                };
                
                let buffer_size = (width * height * 4) as usize;
                let mut buffer = vec![0u8; buffer_size];
                
                let dib_result = GetDIBits(
                    mem_dc,
                    h_bitmap,
                    0,
                    height as u32,
                    Some(buffer.as_mut_ptr() as *mut _),
                    &mut bmi,
                    DIB_RGB_COLORS,
                );
                
                if dib_result == height as i32 {
                    // Convert BGRA to RGBA
                    let rgba_buffer: Vec<u8> = buffer
                        .chunks_exact(4)
                        .flat_map(|bgra| [bgra[2], bgra[1], bgra[0], bgra[3]])
                        .collect();
                    
                    // Create image buffer
                    let img: ImageBuffer<Rgba<u8>, _> =
                        ImageBuffer::from_raw(width as u32, height as u32, rgba_buffer)
                            .expect("Failed to create image buffer");
                    
                    // Convert to DynamicImage for encoding
                    let dyn_img = image::DynamicImage::ImageRgba8(img);
                    
                    // Encode as PNG
                    let mut png_bytes = Vec::new();
                    if let Err(e) = dyn_img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png) {
                        format!("Error: Failed to encode PNG: {}", e)
                    } else {
                        // Encode as base64
                        let base64_str = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
                        format!("data:image/png;base64,{}", base64_str)
                    }
                } else {
                    format!("Error: Failed to get bitmap bits for PID {}", pid)
                }
            } else {
                format!("Error: BitBlt failed for PID {}", pid)
            };
            
            // Cleanup
            SelectObject(mem_dc, old_bitmap);
            DeleteObject(h_bitmap);
            DeleteDC(mem_dc);
            ReleaseDC(hwnd, window_dc);
            
            capture_result
        }
    }
}
