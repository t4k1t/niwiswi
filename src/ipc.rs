use crate::types::{FetchError, Switchable, WindowContainer};
use niri_ipc::socket::Socket;
use niri_ipc::{Request, Window};

pub fn fetch_switchable_windows() -> Result<Vec<Switchable>, FetchError> {
    // Get sorted list of windows that can be switched to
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

    // Sort windows by workspace_id first, then by pos_in_scrolling_layout (column, row), None goes last
    windows.sort_by(|a, b| match a.workspace_id.cmp(&b.workspace_id) {
        std::cmp::Ordering::Equal => {
            match (
                &a.layout.pos_in_scrolling_layout,
                &b.layout.pos_in_scrolling_layout,
            ) {
                (Some((col_a, row_a)), Some((col_b, row_b))) => (col_a, row_a).cmp(&(col_b, row_b)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        }
        other => other,
    });

    // Map to Switchable
    Ok(windows
        .into_iter()
        .map(|win| Switchable {
            window_id: win.id,
            title: win.title.unwrap_or(String::from("")),
            app_id: win.app_id.unwrap_or(String::from("")),
            workspace_id: win.workspace_id.unwrap_or(0),
            is_urgent: win.is_urgent,
        })
        .collect())
}
