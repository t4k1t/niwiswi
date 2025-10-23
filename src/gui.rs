use crate::ipc::fetch_switchable_windows;
use crate::types::{FetchError, Switchable};
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, EventControllerKey, Label, ListBox, ListBoxRow};
use std::rc::Rc;

pub fn create_window_row(win: &Switchable) -> ListBoxRow {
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

pub fn create_main_window(app: &Application) -> Rc<ApplicationWindow> {
    let main_window = ApplicationWindow::builder()
        .application(app)
        .title("Select a Window")
        .default_width(400)
        .default_height(300)
        .build();
    Rc::new(main_window)
}

pub fn create_window_listbox(switchable_windows_rc: &Rc<Vec<Switchable>>) -> ListBox {
    let listbox = ListBox::new();
    for win in switchable_windows_rc.iter() {
        let row = create_window_row(win);
        listbox.append(&row);
    }
    listbox
}

pub fn show_error_dialog(parent: &ApplicationWindow, message: &str) {
    let alert = gtk::AlertDialog::builder()
        .message(message)
        .modal(true)
        .build();
    alert.show(Some(parent));
}

pub fn handle_listbox_key_press(
    controller: &EventControllerKey,
    keyval: gtk::gdk::Key,
    switchable_windows: Rc<Vec<Switchable>>,
    main_window: Rc<ApplicationWindow>,
) -> gtk::glib::Propagation {
    use niri_ipc::socket::Socket;
    use niri_ipc::{Action, Request};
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

pub fn on_activate(app: &Application) {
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

pub fn run_gtk_ui() {
    let app = Application::builder()
        .application_id("com.github.t4k1t.niwiswi")
        .build();

    app.connect_activate(on_activate);
    app.run();
}
