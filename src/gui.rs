use crate::ipc::fetch_switchable_windows;
use crate::types::{FetchError, Switchable};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use log::warn;
use niri_ipc::socket::Socket;
use niri_ipc::{Action, Request};
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

const FALLBACK_CSS: &str = "
label {
    padding: 4px;
}
.text-button {
    border-radius: 0;
    box-shadow: none;
}
.text-button .urgent {
    color: red;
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

pub fn create_main_window(app: &gtk::Application) -> Rc<gtk::ApplicationWindow> {
    let main_window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Select a Window")
        .default_height(100)
        .decorated(false)
        .build();

    let window_rc = Rc::new(main_window);
    let app_rc = Rc::new(app.clone());

    let control_key = gtk::EventControllerKey::new();
    {
        let window_rc = Rc::clone(&window_rc);
        let app_rc = Rc::clone(&app_rc);
        control_key.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window_rc.close();
                app_rc.quit();
            }
            glib::Propagation::Proceed
        });
    }
    window_rc.add_controller(control_key);
    window_rc.connect_close_request(move |_| {
        app_rc.quit();
        glib::Propagation::Proceed
    });

    window_rc
}

pub fn create_buttons(
    switchable_windows: &Rc<Vec<Switchable>>,
    main_window: &Rc<gtk::ApplicationWindow>,
) -> Option<gtk::Box> {
    let button_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();

    if switchable_windows.is_empty() {
        button_row.append(&gtk::Label::new(Some("No open windows")));
        return Some(button_row);
    }

    let mut prev_workspace_id = None;
    let mut workspace_index = 1;

    for win in switchable_windows.iter() {
        // Insert a separator if the workspace changes
        // NOTE: Windows are sorted by workspace already
        if prev_workspace_id != Some(win.workspace_id) {
            let separator = gtk::Label::new(Some(&format!("󰇝 Workspace {} 󰇝", workspace_index)));
            separator.add_css_class("separator");
            button_row.append(&separator);
            prev_workspace_id = Some(win.workspace_id);
            workspace_index += 1;
        }

        let markup = if win.is_urgent {
            format!(
                "  *_{} ({})",
                glib::markup_escape_text(&win.title),
                glib::markup_escape_text(&win.app_id),
            )
        } else {
            format!(
                "  _{} ({})",
                glib::markup_escape_text(&win.title),
                glib::markup_escape_text(&win.app_id),
            )
        };

        let button = gtk::Button::builder().build();
        let label = gtk::Label::new(None);
        label.set_markup(&markup);
        label.set_use_underline(true);
        label.set_xalign(0.0);

        if win.is_urgent {
            label.add_css_class("urgent");
        }

        button.set_child(Some(&label));

        {
            let win_id = win.window_id;
            let main_window = Rc::clone(main_window);
            button.connect_clicked(move |_| {
                if let Ok(mut socket) = Socket::connect() {
                    let _ = socket.send(Request::Action(Action::FocusWindow { id: win_id }));
                }
                main_window.close();
            });
        }

        button_row.append(&button);
    }

    Some(button_row)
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

    let container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let custom_row_opt = create_buttons(&switchable_windows_rc, &main_window_rc);
    if let Some(custom_row) = custom_row_opt {
        container.append(&custom_row);
    }

    main_window_rc.set_child(Some(&container));
    main_window_rc.present();
}

pub fn run_gtk_ui() -> glib::ExitCode {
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
    app.run()
}
