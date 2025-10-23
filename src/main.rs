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

#[derive(Debug)]
enum FetchError {
    IpcUnavailable,
    Other(()),
}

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

fn fetch_switchable_windows() -> Result<Vec<Switchable>, FetchError> {
    let mut my_socket = Socket::connect().map_err(|_| FetchError::IpcUnavailable)?;
    let window_request = Request::Windows;
    let window_response = my_socket
        .send(window_request)
        .map_err(|_| FetchError::Other(()))?;

    let mut windows: Vec<Window> = vec![];

    if let Ok(resp) = &window_response {
        let ser = serde_json::to_string(&resp).map_err(|_| FetchError::Other(()))?;
        let des: WindowContainer = serde_json::from_str(&ser).map_err(|_| FetchError::Other(()))?;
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
    Ok(windows
        .into_iter()
        .map(|win| Switchable {
            window_id: win.id,
            title: win.title.unwrap_or(String::from("")),
            app_id: win.app_id.unwrap_or(String::from("")),
        })
        .collect())
}

fn list_windows(max_len_conf: usize) {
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

            // Use iterators and fold to compute max lengths in a single pass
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

fn show_error_dialog(parent: &ApplicationWindow, message: &str) {
    let alert = gtk::AlertDialog::builder()
        .message(message)
        .modal(true)
        .build();
    alert.show(Some(parent));
}

fn handle_listbox_key_press(
    controller: &EventControllerKey,
    keyval: gtk::gdk::Key,
    switchable_windows: Rc<Vec<Switchable>>,
    main_window: Rc<ApplicationWindow>,
) -> gtk::glib::Propagation {
    match keyval {
        gtk::gdk::Key::Return => {
            if let Some(widget) = controller.widget()
                && let Some(list_box) = widget.downcast_ref::<ListBox>()
                && let Some(row) = list_box.selected_row()
            {
                let idx = row.index() as usize;
                if let Some(win) = switchable_windows.get(idx) {
                    if let Ok(mut my_socket) = Socket::connect() {
                        let _ = my_socket
                            .send(Request::Action(Action::FocusWindow { id: win.window_id }));
                    }
                    main_window.close();
                }
            }
            gtk::glib::Propagation::Stop
        }
        gtk::gdk::Key::Escape => {
            main_window.close();
            gtk::glib::Propagation::Stop
        }
        _ => gtk::glib::Propagation::Proceed,
    }
}

fn on_activate(app: &Application) {
    let main_window_rc = create_main_window(app);

    let windows = match fetch_switchable_windows() {
        Err(FetchError::IpcUnavailable) => {
            show_error_dialog(
                &main_window_rc,
                "Could not connect to niri IPC. Are you running inside a niri session?",
            );
            return;
        }
        Err(e) => {
            show_error_dialog(&main_window_rc, &format!("Error fetching windows: {:?}", e));
            return;
        }
        Ok(windows) => windows,
    };

    let switchable_windows_rc = Rc::new(windows);
    let listbox = create_window_listbox(&switchable_windows_rc);

    // Key controller for Enter/Escape
    let key_controller = EventControllerKey::new();
    let switchable_windows_rc_clone = switchable_windows_rc.clone();
    let main_window_rc_clone = main_window_rc.clone();
    key_controller.connect_key_pressed(move |controller, keyval, _, _| {
        handle_listbox_key_press(
            controller,
            keyval,
            switchable_windows_rc_clone.clone(),
            main_window_rc_clone.clone(),
        )
    });
    listbox.add_controller(key_controller);

    // Select first row and focus listbox
    let listbox_clone = listbox.clone();
    let main_window_clone = main_window_rc.clone();
    gtk::glib::idle_add_local(move || {
        if let Some(first_row) = listbox_clone
            .first_child()
            .and_then(|w| w.downcast::<ListBoxRow>().ok())
        {
            listbox_clone.select_row(Some(&first_row));
        }
        gtk::prelude::GtkWindowExt::set_focus(main_window_clone.as_ref(), Some(&listbox_clone));
        gtk::glib::ControlFlow::Break
    });

    main_window_rc.set_child(Some(&listbox));
    main_window_rc.present();
}

fn run_gtk_ui() {
    let app = Application::builder()
        .application_id("com.github.t4k1t.niwiswi")
        .build();

    app.connect_activate(on_activate);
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
