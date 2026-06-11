use crate::ipc::fetch_switchable_windows;
use crate::types::{FetchError, Switchable};
use gtk::prelude::*;
use gtk::{gio, glib};
use log::warn;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

const FALLBACK_CSS: &str = "
list {
    padding: 8px;
}
";

fn load_css_provider(css_path: Option<&str>) -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    let had_error = Rc::new(Cell::new(false));

    {
        let had_error_cloned = had_error.clone();
        provider.connect_parsing_error(move |_, section, error| {
            let file_str = section
                .file()
                .and_then(|f| f.path())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "<unknown>".to_string());
            warn!("CSS parsing error in {file_str}: {error}");
            had_error_cloned.set(true);
        });
    }

    let css_loaded = if let Some(path) = css_path {
        if Path::new(path).exists() {
            provider.load_from_path(path);
            !had_error.get()
        } else {
            warn!("CSS file {path} does not exist, falling back to embedded CSS.");
            false
        }
    } else {
        false
    };

    if !css_loaded {
        provider.load_from_string(FALLBACK_CSS);
        if had_error.get() {
            warn!("Failed to load fallback embedded CSS.");
        }
    }

    provider
}

pub fn create_window_row(win: &Switchable) -> gtk::ListBoxRow {
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    // TODO: Get icons from the app_id or something
    let id_label = gtk::Label::new(Some(""));
    let title_label = gtk::Label::new(Some(&win.title));
    let appid_label = gtk::Label::new(Some(&win.app_id));
    hbox.append(&id_label);
    hbox.append(&title_label);
    hbox.append(&appid_label);

    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&hbox));
    row.set_selectable(true);
    row
}

pub fn create_main_window(app: &gtk::Application) -> Rc<gtk::ApplicationWindow> {
    let main_window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Select a Window")
        .default_height(100)
        .decorated(false)
        .build();
    Rc::new(main_window)
}

pub fn create_window_listbox(switchable_windows_rc: &Rc<Vec<Switchable>>) -> gtk::ListBox {
    let listbox = gtk::ListBox::new();
    listbox.set_selection_mode(gtk::SelectionMode::Single);
    for win in switchable_windows_rc.iter() {
        let row = create_window_row(win);
        listbox.append(&row);
    }
    if switchable_windows_rc.is_empty() {
        let row = gtk::ListBoxRow::new();
        let no_window_label = gtk::Label::new(Some("No open windows"));
        row.set_child(Some(&no_window_label));
        row.set_selectable(false);
        listbox.append(&row);
    }
    listbox
}

pub fn show_error_dialog_and_quit(
    app: &gtk::Application,
    parent: &gtk::ApplicationWindow,
    message: &str,
) {
    let alert = gtk::AlertDialog::builder()
        .message(message)
        .modal(true)
        .build();
    let app_clone = app.clone();
    alert.choose(Some(parent), None::<&gio::Cancellable>, move |_result| {
        app_clone.quit();
    });
}

pub fn handle_listbox_key_press(
    controller: &gtk::EventControllerKey,
    keyval: gdk::Key,
    switchable_windows: Rc<Vec<Switchable>>,
    main_window: Rc<gtk::ApplicationWindow>,
) -> glib::Propagation {
    use niri_ipc::socket::Socket;
    use niri_ipc::{Action, Request};
    match keyval {
        gdk::Key::Return => {
            if let Some(widget) = controller.widget()
                && let Some(list_box) = widget.downcast_ref::<gtk::ListBox>()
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
            glib::Propagation::Stop
        }
        gdk::Key::Escape => {
            main_window.close();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    }
}

pub fn on_activate(app: &gtk::Application) {
    let main_window_rc = create_main_window(app);

    let windows = match fetch_switchable_windows() {
        Err(FetchError::IpcUnavailable) => {
            show_error_dialog_and_quit(
                app,
                &main_window_rc,
                "Could not connect to niri IPC. Are you running inside a niri session?",
            );
            return;
        }
        Err(e) => {
            show_error_dialog_and_quit(
                app,
                &main_window_rc,
                &format!("Error fetching windows: {:?}", e),
            );
            return;
        }
        Ok(windows) => windows,
    };

    let switchable_windows_rc = Rc::new(windows);
    let listbox = create_window_listbox(&switchable_windows_rc);

    // Key controller for Enter/Escape
    let key_controller = gtk::EventControllerKey::new();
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
    glib::idle_add_local(move || {
        if let Some(first_row) = listbox_clone
            .first_child()
            .and_then(|w| w.downcast::<gtk::ListBoxRow>().ok())
        {
            listbox_clone.select_row(Some(&first_row));
        }
        gtk::prelude::GtkWindowExt::set_focus(main_window_clone.as_ref(), Some(&listbox_clone));
        glib::ControlFlow::Break
    });

    main_window_rc.set_child(Some(&listbox));
    main_window_rc.present();
}

pub fn run_gtk_ui() {
    let app = gtk::Application::builder()
        .application_id("com.github.t4k1t.niwiswi")
        .build();

    app.connect_startup(move |_| {
        let css_path = std::env::var("NIWISWI_CSS").ok();
        let provider = load_css_provider(css_path.as_deref());
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("Could not connect to default display."),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    app.connect_activate(on_activate);
    app.run();
}
