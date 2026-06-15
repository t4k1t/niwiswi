use crate::ipc::fetch_switchable_windows;
use crate::types::{FetchError, SEPARATOR};
use std::cmp::min;

/// Pads a string on the right with spaces up to total_length, or truncates if longer.
pub fn right_pad(s: &str, total_length: usize) -> String {
    if s.chars().count() > total_length {
        return s.chars().take(total_length).collect();
    }
    let mut padded_string = s.to_string();
    let current_length = padded_string.chars().count();

    if current_length < total_length {
        let padding = " ".to_string().repeat(total_length - current_length);
        padded_string.push_str(&padding);
    }
    padded_string
}

/// Lists windows in a formatted table for CLI output.
pub fn list_windows(max_len_conf: usize) {
    match fetch_switchable_windows() {
        Err(FetchError::IpcUnavailable) => {
            eprintln!(
                "Error: Could not connect to niri IPC. Are you running inside a niri session?"
            );
        }
        Err(e) => {
            eprintln!("Error fetching windows: {:?}", e);
        }
        Ok(windows) => {
            if windows.is_empty() {
                println!("No windows found.");
                return;
            }

            let (max_len_win_id, max_len_title, max_len_app_id) =
                windows.iter().fold((0, 0, 0), |(id, title, app), win| {
                    (
                        id.max(win.window_id.to_string().chars().count()),
                        title.max(win.title.chars().count()),
                        app.max(win.app_id.chars().count()),
                    )
                });

            let max_title = min(max_len_title, max_len_conf);
            let max_app_id = min(max_len_app_id, max_len_conf);

            for window in &windows {
                let win_id = format!("{:>width$}", window.window_id, width = max_len_win_id);
                let title = right_pad(&window.title, max_title);
                // Prefix title with asterisk if is_urgent
                let title = if window.is_urgent {
                    format!("*{title}")
                } else {
                    title
                };
                let app_id = right_pad(&window.app_id, max_app_id);

                println!(
                    "{win_id} {sep} {title} {sep} {app_id}",
                    win_id = win_id,
                    sep = SEPARATOR,
                    title = title,
                    app_id = app_id
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_right_pad_shorter() {
        let s = "abc";
        assert_eq!(right_pad(s, 5), "abc  ");
    }

    #[test]
    fn test_right_pad_exact() {
        let s = "hello";
        assert_eq!(right_pad(s, 5), "hello");
    }

    #[test]
    fn test_right_pad_longer() {
        let s = "abcdef";
        assert_eq!(right_pad(s, 4), "abcd");
    }

    #[test]
    fn test_right_pad_unicode() {
        let s = "a😀c";
        assert_eq!(right_pad(s, 5), "a😀c  ");
        assert_eq!(right_pad(s, 2), "a😀");
    }
}
