use clap::{Arg, Command};
use niri_ipc::socket::Socket;
use niri_ipc::{Request, Window};
use serde::Deserialize;
use std::cmp::min;
use std::env;

const SEPARATOR: &str = "󰇝";

#[allow(non_snake_case)]
#[derive(Debug, Deserialize)]
pub struct WindowContainer {
    pub Windows: Vec<Window>,
}

#[derive(Debug, Deserialize)]
pub struct Switchable {
    pub window_id: String,
    pub title: String,
    pub app_id: String,
}

fn right_pad(s: &str, total_length: usize) -> String {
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

fn list_windows(max_len_conf: usize) {
    let mut my_socket = Socket::connect().unwrap();
    let window_request = Request::Windows;
    let window_response = my_socket.send(window_request).unwrap();

    let mut windows: Vec<Switchable> = vec![];
    let mut max_len_win_id = 0;
    let mut max_len_title = 0;
    let mut max_len_app_id = 0;

    if let Ok(resp) = &window_response {
        let ser = serde_json::to_string(&resp);
        let des: WindowContainer = serde_json::from_str(&ser.unwrap()).unwrap();

        for win in &des.Windows {
            let len_win_id = &win.id.checked_ilog10().unwrap_or(0) + 1;
            if len_win_id > max_len_win_id {
                max_len_win_id = len_win_id;
            }

            let len_title = &win.title.clone().unwrap_or("".to_string()).chars().count();
            if *len_title > max_len_title {
                max_len_title = *len_title;
            }

            let len_app_id = &win.app_id.clone().unwrap_or("".to_string()).chars().count();
            if *len_app_id > max_len_app_id {
                max_len_app_id = *len_app_id;
            }

            windows.push(Switchable {
                window_id: win.id.to_string(),
                title: win.title.clone().unwrap_or(String::from("")),
                app_id: win.app_id.clone().unwrap_or(String::from("")),
            });
        }
    }
    for window in windows.iter() {
        println!(
            "{} {separator} {} {separator} {}",
            format_args!(
                "{:>width$}",
                window.window_id,
                width = max_len_win_id as usize
            ),
            right_pad(&window.title, min(max_len_title, max_len_conf)),
            right_pad(&window.app_id, min(max_len_app_id, max_len_conf)),
            separator = SEPARATOR,
        );
    }
}

fn main() {
    let mut cmd = Command::new("niwiswi")
        .about("Window switcher for niri")
        .arg(
            Arg::new("list")
                .long("list")
                .short('l')
                .help("List windows for dmenu-like tools")
                .action(clap::ArgAction::SetTrue),
        );
    let matches = cmd.clone().get_matches();

    let max_len_conf = match env::var("NIRISWI_MAX_CHARS") {
        Ok(value) => value.parse::<usize>().unwrap(),
        Err(_) => 120,
    };

    if matches.get_flag("list") {
        list_windows(max_len_conf);
    } else {
        // TODO: Open GUI
        cmd.print_help().unwrap();
        println!();
        std::process::exit(0);
    }
}
