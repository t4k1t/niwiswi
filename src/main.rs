use clap::{Arg, Command};
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, EventControllerKey, Label, ListBox, ListBoxRow};
use niri_ipc::socket::Socket;
use niri_ipc::{Action, Request, Window};
use serde::Deserialize;
use std::cmp::min;
use std::env;
use std::rc::Rc;

const SEPARATOR: &str = "󰇝";
const DEFAULT_MAX_CHARS: usize = 120;

#[allow(non_snake_case)]
#[derive(Debug, Deserialize)]
pub struct WindowContainer {
    pub Windows: Vec<Window>,
}

#[derive(Debug, Deserialize)]
pub struct Switchable {
    pub window_id: u64,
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

fn fetch_switchable_windows() -> Vec<Switchable> {
    let mut my_socket = Socket::connect().unwrap();
    let window_request = Request::Windows;
    let window_response = my_socket.send(window_request).unwrap();

    let mut windows: Vec<Window> = vec![];

    if let Ok(resp) = &window_response {
        let ser = serde_json::to_string(&resp);
        let des: WindowContainer = serde_json::from_str(&ser.unwrap()).unwrap();
        windows = des.Windows;
    }

    // Sort windows by pos_in_scrolling_layout (column, row), None goes last
    windows.sort_by(|a, b| {
        match (
            &a.layout.pos_in_scrolling_layout,
            &b.layout.pos_in_scrolling_layout,
        ) {
            (Some((col_a, row_a)), Some((col_b, row_b))) => (col_a, row_a).cmp(&(col_b, row_b)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        }
    });

    // Map to Switchable
    windows
        .into_iter()
        .map(|win| Switchable {
            window_id: win.id,
            title: win.title.unwrap_or(String::from("")),
            app_id: win.app_id.unwrap_or(String::from("")),
        })
        .collect()
}

fn list_windows(max_len_conf: usize) {
    let windows = fetch_switchable_windows();

    let mut max_len_win_id = 0;
    let mut max_len_title = 0;
    let mut max_len_app_id = 0;

    for win in &windows {
        let len_win_id = win.window_id.to_string().chars().count();
        if len_win_id > max_len_win_id {
            max_len_win_id = len_win_id;
        }

        let len_title = win.title.chars().count();
        if len_title > max_len_title {
            max_len_title = len_title;
        }

        let len_app_id = win.app_id.chars().count();
        if len_app_id > max_len_app_id {
            max_len_app_id = len_app_id;
        }
    }

    for window in windows.iter() {
        println!(
            "{} {separator} {} {separator} {}",
            format_args!(
                "{:>width$}",
                window.window_id.to_string(),
                width = { max_len_win_id }
            ),
            right_pad(&window.title, min(max_len_title, max_len_conf)),
            right_pad(&window.app_id, min(max_len_app_id, max_len_conf)),
            separator = SEPARATOR,
        );
    }
}

fn get_windows() -> Vec<Switchable> {
    fetch_switchable_windows()
}

fn create_window_row(win: &Switchable) -> ListBoxRow {
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let id_label = Label::new(Some(&win.window_id.to_string()));
    let title_label = Label::new(Some(&win.title));
    let appid_label = Label::new(Some(&win.app_id));
    hbox.append(&id_label);
    hbox.append(&title_label);
    hbox.append(&appid_label);

    let row = ListBoxRow::new();
    row.set_child(Some(&hbox));
    row.set_selectable(true);
    row
}

fn create_main_window(app: &Application) -> Rc<ApplicationWindow> {
    let main_window = ApplicationWindow::builder()
        .application(app)
        .title("Select a Window")
        .default_width(400)
        .default_height(300)
        .build();
    Rc::new(main_window)
}

fn create_window_listbox(switchable_windows_rc: &Rc<Vec<Switchable>>) -> ListBox {
    let listbox = ListBox::new();
    for win in switchable_windows_rc.iter() {
        let row = create_window_row(win);
        listbox.append(&row);
    }
    listbox
}

fn setup_row_activated_handler(
    listbox: &ListBox,
    switchable_windows_rc: Rc<Vec<Switchable>>,
    main_window_rc: Rc<ApplicationWindow>,
) {
    listbox.connect_row_activated(move |_, row| {
        let idx = row.index() as usize;
        if let Some(win) = switchable_windows_rc.get(idx) {
            if let Ok(mut my_socket) = Socket::connect() {
                let _ = my_socket.send(Request::Action(Action::FocusWindow { id: win.window_id }));
            }
            main_window_rc.close();
        }
    });
}

fn setup_key_controller(main_window_rc: Rc<ApplicationWindow>) {
    let key_controller = EventControllerKey::new();
    let main_window_rc_key = main_window_rc.clone();
    key_controller.connect_key_pressed(move |_, keyval, _, _| {
        if keyval == gtk::gdk::Key::Escape {
            main_window_rc_key.close();
        }
        gtk::glib::Propagation::Proceed
    });
    main_window_rc.add_controller(key_controller);
}

fn run_gtk_ui() {
    let app = Application::builder()
        .application_id("com.github.t4k1t.niwiswi")
        .build();

    app.connect_activate(|app| {
        let switchable_windows = get_windows();
        let switchable_windows_rc = Rc::new(switchable_windows);
        let main_window_rc = create_main_window(app);

        let listbox = create_window_listbox(&switchable_windows_rc);
        setup_row_activated_handler(
            &listbox,
            switchable_windows_rc.clone(),
            main_window_rc.clone(),
        );

        let outer_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        outer_box.set_margin_top(8);
        outer_box.set_margin_bottom(8);
        outer_box.set_margin_start(8);
        outer_box.set_margin_end(8);
        outer_box.append(&listbox);

        setup_key_controller(main_window_rc.clone());

        main_window_rc.set_child(Some(&outer_box));
        main_window_rc.set_visible(true);
    });

    app.run();
}

fn main() {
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

    let max_len_conf = match env::var("NIRISWI_MAX_CHARS") {
        Ok(value) => value.parse::<usize>().unwrap(),
        Err(_) => DEFAULT_MAX_CHARS,
    };

    if matches.get_flag("list") {
        list_windows(max_len_conf);
    } else {
        run_gtk_ui();
    }
}
