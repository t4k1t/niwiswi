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

struct SearchItem {
    search_text: String,
    button: gtk::Button,
    group_idx: usize,
}

fn truncate(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        None => s,
        Some((idx, _)) => &s[..idx],
    }
}

fn normalize_query(query: &str) -> String {
    query.trim().to_lowercase()
}

fn apply_filter(query: &str, search_items: &[SearchItem], separators: &[gtk::Label]) {
    let show_all = query.is_empty();

    for item in search_items {
        item.button
            .set_visible(show_all || item.search_text.contains(query));
    }

    for (group_idx, separator) in separators.iter().enumerate() {
        let has_visible_button = search_items
            .iter()
            .any(|item| item.group_idx == group_idx && item.button.is_visible());
        separator.set_visible(has_visible_button);
    }
}

fn activate_first_match(query: &str, search_items: &[SearchItem]) {
    if query.is_empty() {
        return;
    }

    if let Some(item) = search_items
        .iter()
        .find(|item| item.search_text.contains(query) && item.button.is_visible())
    {
        item.button.emit_clicked();
    }
}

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

pub fn create_main_window(app: &gtk::Application) -> gtk::ApplicationWindow {
    let main_window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Select a Window")
        .default_height(100)
        .decorated(false)
        .build();

    let window = main_window;

    let control_key = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        let app = app.clone();
        control_key.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                app.quit();
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(control_key);
    let app = app.clone();
    window.connect_close_request(move |_| {
        app.quit();
        glib::Propagation::Proceed
    });

    window
}

fn create_buttons(
    switchable_windows: &[Switchable],
    main_window: &gtk::ApplicationWindow,
    max_len_conf: usize,
) -> (gtk::Box, Vec<SearchItem>, Vec<gtk::Label>) {
    let button_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let mut search_items: Vec<SearchItem> = Vec::new();
    let mut separators: Vec<gtk::Label> = Vec::new();

    if switchable_windows.is_empty() {
        button_row.append(&gtk::Label::new(Some("No open windows")));
        return (button_row, search_items, separators);
    }

    let mut prev_workspace_id = None;
    let mut workspace_index = 1;
    let mut workspace_group_idx = 0;

    for switchable_window in switchable_windows.iter() {
        // Insert a separator if the workspace changes
        // NOTE: Windows are sorted by workspace already
        if prev_workspace_id != Some(switchable_window.workspace_id) {
            let separator = gtk::Label::new(Some(&format!("󰇝 Workspace {} 󰇝", workspace_index)));
            separator.add_css_class("separator");
            button_row.append(&separator);
            separators.push(separator);
            workspace_group_idx = separators.len() - 1;
            prev_workspace_id = Some(switchable_window.workspace_id);
            workspace_index += 1;
        }

        let button = build_window_button(switchable_window, main_window, max_len_conf);

        button_row.append(&button);
        search_items.push(SearchItem {
            search_text: format!("{} {}", switchable_window.title, switchable_window.app_id)
                .to_lowercase(),
            button,
            group_idx: workspace_group_idx,
        });
    }

    (button_row, search_items, separators)
}

fn build_window_button(
    switchable_window: &Switchable,
    main_window: &gtk::ApplicationWindow,
    max_len_conf: usize,
) -> gtk::Button {
    let markup = if switchable_window.is_urgent {
        format!(
            "  *_{} ({})",
            glib::markup_escape_text(truncate(&switchable_window.title, max_len_conf)),
            glib::markup_escape_text(&switchable_window.app_id),
        )
    } else {
        format!(
            "  _{} ({})",
            glib::markup_escape_text(truncate(&switchable_window.title, max_len_conf)),
            glib::markup_escape_text(&switchable_window.app_id),
        )
    };

    let button = gtk::Button::builder().build();
    let label = gtk::Label::new(None);
    label.set_markup(&markup);
    label.set_use_underline(true);
    label.set_xalign(0.0);

    if switchable_window.is_urgent {
        label.add_css_class("urgent");
    }

    button.set_child(Some(&label));

    let window_id = switchable_window.window_id;
    let main_window = main_window.clone();
    button.connect_clicked(move |_| {
        if let Ok(mut socket) = Socket::connect() {
            let _ = socket.send(Request::Action(Action::FocusWindow { id: window_id }));
        }
        main_window.close();
    });

    button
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

pub fn on_activate(app: &gtk::Application, enable_search_bar: bool, max_len_conf: usize) {
    let main_window = create_main_window(app);

    let switchable_windows = match fetch_switchable_windows() {
        Err(FetchError::IpcUnavailable) => {
            show_error_dialog_and_quit(
                app,
                &main_window,
                "Could not connect to niri IPC. Are you running inside a niri session?",
            );
            return;
        }
        Err(e) => {
            show_error_dialog_and_quit(
                app,
                &main_window,
                &format!("Error fetching windows: {:?}", e),
            );
            return;
        }
        Ok(switchable_windows) => switchable_windows,
    };

    let container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let (custom_row, search_items, separators) =
        create_buttons(&switchable_windows, &main_window, max_len_conf);
    let search_bar = gtk::SearchBar::builder().valign(gtk::Align::Start).build();
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_hexpand(true);
    search_bar.set_child(Some(&search_entry));
    search_bar.connect_entry(&search_entry);

    if enable_search_bar {
        search_bar.set_search_mode(true);
    }

    // Close application instead of search bar on ESC
    {
        let control_key = gtk::EventControllerKey::new();
        let window = main_window.clone();
        let app = app.clone();
        control_key.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                app.quit();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        search_entry.add_controller(control_key);
    }

    let search_items_rc = Rc::new(search_items);
    let separators_rc = Rc::new(separators);
    {
        let search_items_rc = Rc::clone(&search_items_rc);
        let separators_rc = Rc::clone(&separators_rc);
        search_entry.connect_changed(move |search_entry| {
            let query = normalize_query(search_entry.text().as_ref());
            apply_filter(&query, search_items_rc.as_ref(), separators_rc.as_ref());
        });
    }

    {
        let search_items_rc = Rc::clone(&search_items_rc);
        search_entry.connect_activate(move |search_entry| {
            let query = normalize_query(search_entry.text().as_ref());
            activate_first_match(&query, search_items_rc.as_ref());
        });
    }

    container.append(&search_bar);
    container.append(&custom_row);

    main_window.set_child(Some(&container));
    main_window.present();
}

pub fn run_gtk_ui(enable_search_bar: bool, max_len_conf: usize) -> glib::ExitCode {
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
    app.connect_activate(move |app| on_activate(app, enable_search_bar, max_len_conf));
    app.run()
}
