mod cli;
mod gui;
mod ipc;
mod types;

use clap::{Arg, Command};
use std::env;

const DEFAULT_MAX_CHARS: usize = 120;

fn main() {
    env_logger::init();

    let cmd = Command::new("niwiswi")
        .about("Window switcher for niri")
        .arg(
            Arg::new("list")
                .long("list")
                .short('l')
                .help("List windows for dmenu-like tools")
                .action(clap::ArgAction::SetTrue),
        );
    let matches = cmd.clone().get_matches();

    let max_len_conf = env::var("NIWISWI_MAX_CHARS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(DEFAULT_MAX_CHARS);

    let enable_search_bar: bool = std::env::var("NIWISWI_SEARCH_ON_START")
        .unwrap_or("false".to_string())
        .trim()
        .parse()
        .unwrap_or(false);

    if matches.get_flag("list") {
        cli::list_windows(max_len_conf);
    } else {
        // TODO: Handle max_len_conf in GUI
        gui::run_gtk_ui(enable_search_bar);
    }
}
