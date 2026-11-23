//! Editable projects in the WebOS window. The host owns account I/O and file revisions.

use super::{App, fs, wake};
use crate::editor::{Editor, Pending};
use crate::ui::UiAction;
use oxy_doc::format;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

thread_local! {
    static APP: RefCell<Weak<RefCell<App>>> = const { RefCell::new(Weak::new()) };
    static REQUEST: Cell<Option<&'static str>> = const { Cell::new(None) };
    static CONTINUE: Cell<Option<u64>> = const { Cell::new(None) };
    static OPEN_SEQUENCE: Cell<u64> = const { Cell::new(0) };
}

/// winit owns the event handler. The Files exports borrow the same editor between events.
pub(super) struct Handler(Rc<RefCell<App>>);

impl Handler {
    pub(super) fn new(app: App) -> Self {
        let app = Rc::new(RefCell::new(app));
        APP.with_borrow_mut(|slot| *slot = Rc::downgrade(&app));
        Self(app)
    }
}

impl ApplicationHandler for Handler {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.0.borrow_mut().new_events(event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.0.borrow_mut().resumed(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: ()) {
        self.0.borrow_mut().user_event(event_loop, event);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.0.borrow_mut().window_event(event_loop, id, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.0.borrow_mut().about_to_wait(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.0.borrow_mut().suspended(event_loop);
    }
}

pub(crate) fn hosted() -> bool {
    web_sys::window().and_then(|window| window.location().search().ok()).is_some_and(|query| query == "?webos")
}

pub(crate) fn request(action: UiAction, editor: &mut Editor) -> bool {
    if !hosted() {
        return false;
    }
    let request = match action {
        UiAction::Open => "open",
        UiAction::Save => "save",
        UiAction::SaveAs => "save-as",
        UiAction::SaveThenContinue => {
            CONTINUE.set(id(editor));
            REQUEST.set(Some("save"));
            return true;
        }
        _ => {
            editor.status = "This file command is unavailable in the WebOS window.".into();
            return true;
        }
    };
    CONTINUE.set(None);
    REQUEST.set(Some(request));
    true
}

fn with_app<T>(operation: impl FnOnce(&mut App) -> T) -> Option<T> {
    let app = APP.with_borrow(Weak::upgrade)?;
    let mut app = app.try_borrow_mut().ok()?;
    Some(operation(&mut app))
}

fn id(editor: &Editor) -> Option<u64> {
    editor.documents.get(editor.active_document).map(|doc| doc.id)
}

fn project_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".oxb") && !name.chars().any(|ch| matches!(ch, '/' | '\\') || ch.is_control())
}

fn revision(doc_id: u64, bytes: &[u8]) -> String {
    format!("{doc_id}:{:x}", Sha256::digest(bytes))
}

#[wasm_bindgen]
pub fn workspace_ready() -> bool {
    with_app(|app| app.gfx.is_some()).unwrap_or(false)
}

#[wasm_bindgen]
pub fn take_file_request() -> Option<String> {
    REQUEST.take().map(str::to_owned)
}

#[wasm_bindgen]
pub fn project_identity() -> Option<String> {
    with_app(|app| id(&app.editor).map(|doc_id| doc_id.to_string())).flatten()
}

#[wasm_bindgen]
pub fn project_dirty() -> bool {
    with_app(|app| app.editor.documents.iter().any(|doc| doc.is_dirty())).unwrap_or(false)
}

#[wasm_bindgen]
pub fn open_project(name: &str, bytes: &[u8]) -> bool {
    if !project_name(name) || !bytes.starts_with(format::MAGIC) {
        return false;
    }
    let opened = with_app(|app| {
        let editor = &mut app.editor;
        let sequence = OPEN_SEQUENCE.get() + 1;
        OPEN_SEQUENCE.set(sequence);
        let path = PathBuf::from(format!("/tmp/webos/open-{sequence}")).join(name);
        let welcome = editor.show_welcome;
        fs::put(&path, bytes.to_vec());
        let opened = editor.open_project(&path);
        if !opened {
            editor.show_welcome = welcome;
            if let Err(error) = fs::remove_file(&path) {
                log::warn!("Could not clear rejected project: {error}");
            }
        }
        CONTINUE.set(None);
        opened
    });
    wake();
    opened.unwrap_or(false)
}

#[wasm_bindgen]
pub fn project_snapshot() -> Result<js_sys::Object, JsValue> {
    let (bytes, revision) = with_app(|app| {
        let editor = &app.editor;
        let doc_id = id(editor).ok_or("Open or create a project first.")?;
        if editor.is_stroking() || editor.job.as_ref().is_some_and(|job| job.holds_levels) {
            return Err("Finish editing the model before saving.");
        }
        let bytes = format::encode(&editor.scene_data());
        let revision = revision(doc_id, &bytes);
        Ok((bytes, revision))
    })
    .ok_or(JsValue::from_str("The editor is still starting."))?
    .map_err(JsValue::from_str)?;

    let snapshot = js_sys::Object::new();
    js_sys::Reflect::set(&snapshot, &"bytes".into(), &js_sys::Uint8Array::from(bytes.as_slice()))?;
    js_sys::Reflect::set(&snapshot, &"revision".into(), &revision.into())?;
    Ok(snapshot)
}

#[wasm_bindgen]
pub fn project_saved(expected: &str, name: &str) -> bool {
    if !project_name(name) {
        return false;
    }
    let saved = with_app(|app| {
        let editor = &mut app.editor;
        let Some(doc_id) = id(editor) else {
            return false;
        };
        if editor.is_stroking()
            || editor.job.as_ref().is_some_and(|job| job.holds_levels)
            || revision(doc_id, &format::encode(&editor.scene_data())) != expected
        {
            return false;
        }
        let path = editor.path.as_ref().map_or_else(
            || PathBuf::from(format!("/tmp/webos/save-{doc_id}")).join(name),
            |path| path.with_file_name(name),
        );
        if !editor.save(&path) {
            return false;
        }
        if CONTINUE.take() == Some(doc_id)
            && let Some(pending) = editor.pending.take()
        {
            if matches!(pending, Pending::Quit) && editor.documents.iter().any(|doc| doc.is_dirty()) {
                editor.pending = Some(pending);
            } else {
                editor.perform(pending);
            }
        }
        true
    });
    wake();
    saved.unwrap_or(false)
}

#[wasm_bindgen]
pub fn workspace_status(message: &str) {
    with_app(|app| app.editor.status = message.to_owned());
    wake();
}
