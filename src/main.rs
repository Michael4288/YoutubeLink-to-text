#![windows_subsystem = "windows"]

mod transcript;
mod preferences;
mod export;
mod track_filter;
mod queue;

use std::{
    collections::HashSet,
    ffi::{c_void, OsString},
    mem,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr,
    sync::{atomic::{AtomicBool, Ordering}, Arc},
    thread,
};

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_BORDER: u32 = 0x00800000;
const WS_VSCROLL: u32 = 0x00200000;
const ES_LEFT: u32 = 0;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_READONLY: u32 = 0x0800;
const BS_PUSHBUTTON: u32 = 0;
const WM_CREATE: u32 = 0x0001;
const WM_SIZE: u32 = 0x0005;
const WM_COMMAND: u32 = 0x0111;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_GETMINMAXINFO: u32 = 0x0024;
const EN_CHANGE: usize = 0x0300;
const WM_DESTROY: u32 = 0x0002;
const WM_APP_RESULT: u32 = 0x8001;
const WM_APP_TRACKS: u32 = 0x8002;
const WM_APP_QUEUE_UPDATE: u32 = 0x8003;
const WM_APP_QUEUE_DONE: u32 = 0x8004;
const SW_SHOW: i32 = 5;
const WM_SETFONT: u32 = 0x0030;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;
const IDC_URL: i32 = 101;
const IDC_FETCH: i32 = 102;
const IDC_TEXT: i32 = 103;
const IDC_COPY: i32 = 104;
const IDC_STATUS: i32 = 105;
const IDC_DISCOVER: i32 = 107;
const IDC_TRACKS: i32 = 108;
const IDC_TITLE: i32 = 109;
const IDC_INTRO: i32 = 110;
const IDC_VIDEO_LABEL: i32 = 111;
const IDC_TRACKS_LABEL: i32 = 112;
const IDC_TRACKS_HELP: i32 = 113;
const IDC_RESULT_LABEL: i32 = 114;
const IDC_SAVE: i32 = 115;
const IDC_FILTER: i32 = 116;
const IDC_FILTER_LABEL: i32 = 117;
const IDC_QUEUE: i32 = 118;
const IDC_CANCEL_QUEUE: i32 = 119;
const OFN_OVERWRITEPROMPT: u32 = 0x00000002;
const OFN_NOCHANGEDIR: u32 = 0x00000008;
const OFN_PATHMUSTEXIST: u32 = 0x00000800;
const OFN_EXPLORER: u32 = 0x00080000;
const LBS_NOTIFY: u32 = 0x0001;
const LBS_EXTENDEDSEL: u32 = 0x0800;
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETSEL: u32 = 0x0185;
const LB_GETSEL: u32 = 0x0187;
const GWLP_USERDATA: i32 = -21;

#[derive(Default)]
struct AppState {
    tracks: Vec<transcript::SubtitleTrack>,
    selected_tracks: HashSet<track_filter::TrackIdentity>,
    filter: String,
    multi_input: bool,
    queue_items: Vec<queue::QueueItem>,
    queue_ready: bool,
    queue_cancel: Option<Arc<AtomicBool>>,
}

#[repr(C)]
struct Point { x: i32, y: i32 }

#[repr(C)]
struct MinMaxInfo {
    reserved: Point,
    max_size: Point,
    max_position: Point,
    min_track_size: Point,
    max_track_size: Point,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    wparam: Wparam,
    lparam: Lparam,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Hinstance,
    icon: Hwnd,
    cursor: Hwnd,
    background: Hwnd,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct OpenFileNameW {
    size: u32,
    owner: Hwnd,
    instance: Hinstance,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    default_extension: *const u16,
    custom_data: isize,
    hook: *mut c_void,
    template_name: *const u16,
    reserved: *mut c_void,
    reserved_size: u32,
    flags_ex: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClassW) -> u16;
    fn CreateWindowExW(ex_style: u32, class: *const u16, title: *const u16, style: u32,
        x: i32, y: i32, width: i32, height: i32, parent: Hwnd, menu: Hwnd,
        instance: Hinstance, param: *mut c_void) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> Lresult;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> i32;
    fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, max: i32) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
    fn GetDlgItem(hwnd: Hwnd, id: i32) -> Hwnd;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn SetFocus(hwnd: Hwnd) -> Hwnd;
    fn EnableWindow(hwnd: Hwnd, enable: i32) -> i32;
    fn ShowWindow(hwnd: Hwnd, command: i32) -> i32;
    fn UpdateWindow(hwnd: Hwnd) -> i32;
    fn MoveWindow(hwnd: Hwnd, x: i32, y: i32, width: i32, height: i32, repaint: i32) -> i32;
    fn OpenClipboard(hwnd: Hwnd) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, memory: Hwnd) -> Hwnd;
    fn CloseClipboard() -> i32;
    fn SendMessageW(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
    fn SetBkMode(dc: Hwnd, mode: i32) -> i32;
    fn SetBkColor(dc: Hwnd, color: u32) -> u32;
    fn SetTextColor(dc: Hwnd, color: u32) -> u32;
    fn GetSysColorBrush(index: i32) -> Hwnd;
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetSaveFileNameW(file_name: *mut OpenFileNameW) -> i32;
    fn CommDlgExtendedError() -> u32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32,
        italic: u32, underline: u32, strikeout: u32, charset: u32, out_precision: u32,
        clip_precision: u32, quality: u32, pitch_and_family: u32, face: *const u16) -> Hwnd;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hinstance;
    fn GlobalAlloc(flags: u32, bytes: usize) -> Hwnd;
    fn GlobalLock(memory: Hwnd) -> *mut c_void;
    fn GlobalUnlock(memory: Hwnd) -> i32;
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_text(hwnd: Hwnd, value: &str) {
    let text = wide(value);
    unsafe { SetWindowTextW(hwnd, text.as_ptr()); }
}

unsafe fn app_state(hwnd: Hwnd) -> &'static mut AppState {
    &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState)
}

unsafe fn control_text(hwnd: Hwnd, id: i32) -> String {
    let control = GetDlgItem(hwnd, id);
    let length = GetWindowTextLengthW(control).max(0) as usize;
    let mut buffer = vec![0u16; length + 1];
    GetWindowTextW(control, buffer.as_mut_ptr(), buffer.len() as i32);
    String::from_utf16_lossy(&buffer[..length])
}

unsafe fn sync_visible_selection(hwnd: Hwnd, state: &mut AppState) {
    let visible = track_filter::visible_indices(&state.tracks, &state.filter);
    let list = GetDlgItem(hwnd, IDC_TRACKS);
    let selected_visible = visible
        .iter()
        .enumerate()
        .filter_map(|(row, track_index)| {
            (SendMessageW(list, LB_GETSEL, row, 0) > 0).then_some(*track_index)
        })
        .collect::<HashSet<_>>();
    track_filter::update_visible_selection(
        &mut state.selected_tracks,
        &state.tracks,
        &visible,
        &selected_visible,
    );
}

unsafe fn render_tracks(hwnd: Hwnd, state: &AppState) -> usize {
    let list = GetDlgItem(hwnd, IDC_TRACKS);
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    let visible = track_filter::visible_indices(&state.tracks, &state.filter);
    for (row, index) in visible.iter().enumerate() {
        let track = &state.tracks[*index];
        let label = wide(&track.display_name());
        SendMessageW(list, LB_ADDSTRING, 0, label.as_ptr() as Lparam);
        if state.selected_tracks.contains(&track_filter::identity(track)) {
            SendMessageW(list, LB_SETSEL, 1, row as Lparam);
        }
    }
    visible.len()
}

fn selected_language_codes(state: &AppState) -> Vec<String> {
    let mut codes = Vec::new();
    for track in &state.tracks {
        if state.selected_tracks.contains(&track_filter::identity(track))
            && !codes.contains(&track.code)
        {
            codes.push(track.code.clone());
        }
    }
    codes
}

fn save_dialog(owner: Hwnd, suggested_name: &str) -> Result<Option<PathBuf>, String> {
    let filter = wide("Texto sin formato (*.txt)\0*.txt\0\0");
    let title = wide("Guardar transcripción");
    let extension = wide("txt");
    let mut file = vec![0u16; 32_768];
    let suggested = suggested_name.encode_utf16().take(file.len() - 1).collect::<Vec<_>>();
    file[..suggested.len()].copy_from_slice(&suggested);
    let mut dialog = OpenFileNameW {
        size: mem::size_of::<OpenFileNameW>() as u32,
        owner,
        instance: ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: ptr::null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: ptr::null_mut(),
        max_file_title: 0,
        initial_dir: ptr::null(),
        title: title.as_ptr(),
        flags: OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER,
        file_offset: 0,
        file_extension: 0,
        default_extension: extension.as_ptr(),
        custom_data: 0,
        hook: ptr::null_mut(),
        template_name: ptr::null(),
        reserved: ptr::null_mut(),
        reserved_size: 0,
        flags_ex: 0,
    };
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(None) } else { Err(format!("No se pudo abrir el diálogo para guardar (código 0x{error:X}).")) };
    }
    let length = file.iter().position(|unit| *unit == 0).unwrap_or(file.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&file[..length]))))
}

fn create_control(parent: Hwnd, class: &str, label: &str, id: i32, style: u32,
    x: i32, y: i32, width: i32, height: i32) -> Hwnd {
    let class = wide(class);
    let label = wide(label);
    unsafe {
        CreateWindowExW(0, class.as_ptr(), label.as_ptr(), WS_CHILD | WS_VISIBLE | style,
            x, y, width, height, parent, id as Hwnd, GetModuleHandleW(ptr::null()), ptr::null_mut())
    }
}

unsafe extern "system" fn window_proc(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    match message {
        WM_CREATE => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(Box::<AppState>::default()) as isize);
            create_control(hwnd, "STATIC", "Texto de YouTube", IDC_TITLE, 0, 32, 24, 720, 38);
            create_control(hwnd, "STATIC", "Obtén, revisa y copia subtítulos en unos pasos.", IDC_INTRO, 0, 34, 66, 720, 26);
            create_control(hwnd, "STATIC", "1   VIDEO", IDC_VIDEO_LABEL, 0, 34, 118, 400, 24);
            create_control(hwnd, "STATIC", "Pega uno o varios enlaces, uno por línea", 0, 0, 34, 148, 480, 22);
            create_control(hwnd, "EDIT", "", IDC_URL, WS_BORDER | ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | WS_VSCROLL, 34, 176, 650, 60);
            create_control(hwnd, "BUTTON", "Buscar idiomas", IDC_DISCOVER, BS_PUSHBUTTON, 700, 176, 150, 34);
            create_control(hwnd, "STATIC", "2   IDIOMA", IDC_TRACKS_LABEL, 0, 34, 244, 400, 24);
            create_control(hwnd, "STATIC", "Elige una o más pistas. Se selecciona una por defecto.", IDC_TRACKS_HELP, 0, 34, 272, 700, 22);
            create_control(hwnd, "STATIC", "Filtrar por idioma, nombre o fuente", IDC_FILTER_LABEL, 0, 34, 298, 330, 22);
            create_control(hwnd, "EDIT", "", IDC_FILTER, WS_BORDER | ES_LEFT, 34, 322, 816, 30);
            create_control(hwnd, "LISTBOX", "", IDC_TRACKS, WS_BORDER | WS_VSCROLL | LBS_NOTIFY | LBS_EXTENDEDSEL, 34, 360, 816, 56);
            create_control(hwnd, "BUTTON", "Cancelar cola", IDC_CANCEL_QUEUE, BS_PUSHBUTTON, 376, 430, 150, 38);
            create_control(hwnd, "BUTTON", "Preparar cola", IDC_QUEUE, BS_PUSHBUTTON, 536, 430, 150, 38);
            create_control(hwnd, "BUTTON", "Obtener texto", IDC_FETCH, BS_PUSHBUTTON, 696, 430, 150, 38);
            create_control(hwnd, "STATIC", "3   RESULTADO", IDC_RESULT_LABEL, 0, 34, 492, 500, 26);
            create_control(hwnd, "EDIT", "", IDC_TEXT, WS_BORDER | WS_VSCROLL | ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY,
                34, 526, 816, 220);
            create_control(hwnd, "BUTTON", "Copiar texto", IDC_COPY, BS_PUSHBUTTON, 700, 488, 150, 34);
            create_control(hwnd, "BUTTON", "Guardar texto", IDC_SAVE, BS_PUSHBUTTON, 550, 488, 140, 34);
            create_control(hwnd, "STATIC", "Pega un enlace para comenzar.", IDC_STATUS, 0, 34, 772, 760, 28);
            let regular_name = wide("Segoe UI");
            let regular = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, regular_name.as_ptr());
            let title = CreateFontW(-28, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, regular_name.as_ptr());
            let section = CreateFontW(-16, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, regular_name.as_ptr());
            for id in [IDC_INTRO, IDC_VIDEO_LABEL, IDC_TRACKS_LABEL, IDC_TRACKS_HELP, IDC_FILTER_LABEL, IDC_FILTER, IDC_RESULT_LABEL, IDC_URL, IDC_TRACKS, IDC_TEXT, IDC_STATUS, IDC_DISCOVER, IDC_FETCH, IDC_COPY, IDC_SAVE, IDC_QUEUE, IDC_CANCEL_QUEUE] {
                SendMessageW(GetDlgItem(hwnd, id), WM_SETFONT, regular as usize, 1);
            }
            SendMessageW(GetDlgItem(hwnd, IDC_TITLE), WM_SETFONT, title as usize, 1);
            for id in [IDC_VIDEO_LABEL, IDC_TRACKS_LABEL, IDC_RESULT_LABEL] {
                SendMessageW(GetDlgItem(hwnd, id), WM_SETFONT, section as usize, 1);
            }
            EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
            EnableWindow(GetDlgItem(hwnd, IDC_COPY), 0);
            EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
            EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
            EnableWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), 0);
            0
        }
        WM_SIZE => {
            let width = (lparam as u32 & 0xffff) as i32;
            let height = ((lparam as u32 >> 16) & 0xffff) as i32;
            let content_width = (width - 68).max(500);
            let output_height = (height - 584).max(170);
            for id in [IDC_TITLE, IDC_INTRO] { MoveWindow(GetDlgItem(hwnd, id), 34, if id == IDC_TITLE { 24 } else { 66 }, content_width, if id == IDC_TITLE { 38 } else { 26 }, 1); }
            MoveWindow(GetDlgItem(hwnd, IDC_VIDEO_LABEL), 34, 118, content_width, 24, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_TRACKS_LABEL), 34, 244, content_width, 24, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_TRACKS_HELP), 34, 272, content_width, 22, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_FILTER_LABEL), 34, 298, 120, 22, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_FILTER), 160, 294, (content_width - 126).max(250), 30, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_URL), 34, 176, (content_width - 166).max(220), 60, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_DISCOVER), width - 184, 176, 150, 34, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_TRACKS), 34, 332, content_width, 84, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), width - 504, 430, 150, 38, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_QUEUE), width - 344, 430, 150, 38, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_FETCH), width - 184, 430, 150, 38, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_RESULT_LABEL), 34, 492, content_width - 320, 26, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_SAVE), width - 334, 488, 140, 34, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_COPY), width - 184, 488, 150, 34, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_TEXT), 34, 526, content_width, output_height, 1);
            MoveWindow(GetDlgItem(hwnd, IDC_STATUS), 34, height - 48, content_width, 28, 1);
            0
        }
        WM_GETMINMAXINFO => {
            let limits = &mut *(lparam as *mut MinMaxInfo);
            limits.min_track_size.x = 760;
            limits.min_track_size.y = 820;
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = wparam as Hwnd;
            let mut color = 0x00352A22;
            if lparam as Hwnd == GetDlgItem(hwnd, IDC_STATUS) {
                let control = lparam as Hwnd;
                let length = GetWindowTextLengthW(control).max(0) as usize;
                let mut buffer = vec![0u16; length + 1];
                GetWindowTextW(control, buffer.as_mut_ptr(), buffer.len() as i32);
                let status = String::from_utf16_lossy(&buffer[..length]);
                color = if status.starts_with('✓') { 0x00346516 }
                    else if status.starts_with('!') { 0x001C1CB9 }
                    else if status.contains("Buscando") || status.contains("Descargando") { 0x00D84E1D }
                    else { 0x00556947 };
            }
            SetTextColor(dc, color);
            if message == WM_CTLCOLORSTATIC {
                SetBkMode(dc, 1);
            } else {
                SetBkColor(dc, 0x00FFFFFF);
            }
            GetSysColorBrush(5) as Lresult
        }
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            if id == IDC_URL && (wparam >> 16) == EN_CHANGE {
                let state = app_state(hwnd);
                state.tracks.clear();
                state.selected_tracks.clear();
                state.filter.clear();
                state.multi_input = false;
                state.queue_items.clear();
                state.queue_ready = false;
                set_text(GetDlgItem(hwnd, IDC_FILTER), "");
                set_text(GetDlgItem(hwnd, IDC_QUEUE), "Preparar cola");
                SendMessageW(GetDlgItem(hwnd, IDC_TRACKS), LB_RESETCONTENT, 0, 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 1);
                EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 1);
                EnableWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), 0);
                set_text(GetDlgItem(hwnd, IDC_TEXT), "");
                EnableWindow(GetDlgItem(hwnd, IDC_COPY), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
                set_text(GetDlgItem(hwnd, IDC_STATUS), "El enlace cambió. Busca de nuevo los idiomas.");
            } else if id == IDC_FILTER && (wparam >> 16) == EN_CHANGE {
                let state = app_state(hwnd);
                sync_visible_selection(hwnd, state);
                state.filter = control_text(hwnd, IDC_FILTER);
                let count = render_tracks(hwnd, state);
                SetFocus(GetDlgItem(hwnd, IDC_FILTER));
                if count == 0 && !state.tracks.is_empty() {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "No hay pistas coincidentes. Borra el filtro para ver todas.");
                } else {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Filtro local aplicado; las selecciones ocultas se conservan.");
                }
            } else if id == IDC_DISCOVER {
                let input = control_text(hwnd, IDC_URL);
                let plan = queue::prepare(&input);
                let Some(url) = plan.iter().find_map(|item| item.url.clone()) else {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Pega primero un enlace de YouTube.");
                    set_text(GetDlgItem(hwnd, IDC_TEXT), &queue::render(&plan));
                    return 0;
                };
                let state = app_state(hwnd);
                state.multi_input = plan.len() > 1;
                EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_URL), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
                set_text(GetDlgItem(hwnd, IDC_TEXT), "Consultando las pistas de subtítulos…");
                set_text(GetDlgItem(hwnd, IDC_STATUS), "Buscando idiomas…");
                let window = hwnd as isize;
                let (yt_dlp, deno) = tool_paths();
                thread::spawn(move || {
                    let result = transcript::discover(&url, yt_dlp.as_deref(), deno.as_deref());
                    let payload = Box::into_raw(Box::new(result));
                    unsafe { PostMessageW(window as Hwnd, WM_APP_TRACKS, 0, payload as Lparam); }
                });
            } else if id == IDC_FETCH {
                let input = control_text(hwnd, IDC_URL);
                let urls = input.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>();
                if urls.len() > 1 {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Prepara la cola para procesar varios videos.");
                    return 0;
                }
                let Some(url) = urls.first().map(|url| (*url).to_owned()) else {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Pega primero un enlace de YouTube.");
                    return 0;
                };
                let state = app_state(hwnd);
                if state.queue_ready {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Revisa la cola y pulsa «Iniciar cola».");
                    return 0;
                }
                sync_visible_selection(hwnd, state);
                let codes = selected_language_codes(state);
                if codes.is_empty() {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Primero busca los idiomas y selecciona una o más pistas.");
                    return 0;
                }
                let languages = codes.join(",");
                if languages.is_empty() {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Selecciona al menos una pista.");
                    return 0;
                }
                let preferences_warning = preferences::save_selected_languages(&languages).err();
                EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_COPY), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_URL), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
                set_text(GetDlgItem(hwnd, IDC_TEXT), "Obteniendo las pistas seleccionadas…");
                set_text(GetDlgItem(hwnd, IDC_STATUS), "Descargando subtítulos…");
                let window = hwnd as isize;
                let (yt_dlp, deno) = tool_paths();
                thread::spawn(move || {
                    let executable = yt_dlp.filter(|path| path.exists());
                    let runtime = deno.filter(|path| path.exists());
                    let result = transcript::fetch(&url, &languages, executable.as_deref(), runtime.as_deref());
                    let result = match (result, preferences_warning) {
                        (Ok(text), Some(warning)) => Ok(format!("{text}\r\n\r\nNota: {warning}")),
                        (Err(error), Some(warning)) => Err(format!("{error}\r\n{warning}")),
                        (result, None) => result,
                    };
                    let payload = Box::into_raw(Box::new(result));
                    unsafe { PostMessageW(window as Hwnd, WM_APP_RESULT, 0, payload as Lparam); }
                });
            } else if id == IDC_QUEUE {
                let state = app_state(hwnd);
                if !state.queue_ready {
                    let plan = queue::prepare(&control_text(hwnd, IDC_URL));
                    if plan.is_empty() {
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "Agrega al menos un enlace, uno por línea.");
                        return 0;
                    }
                    let has_valid = plan.iter().any(|item| item.status == queue::QueueStatus::Pending);
                    state.queue_items = plan;
                    state.queue_ready = has_valid;
                    set_text(GetDlgItem(hwnd, IDC_TEXT), &queue::render(&state.queue_items));
                    if has_valid {
                        set_text(GetDlgItem(hwnd, IDC_QUEUE), "Iniciar cola");
                        EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "Revisa las líneas inválidas y pulsa «Iniciar cola» para procesar las válidas.");
                    } else {
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "No hay enlaces válidos para procesar.");
                    }
                    return 0;
                }

                sync_visible_selection(hwnd, state);
                let languages = selected_language_codes(state).join(",");
                if languages.is_empty() {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Busca idiomas y selecciona las pistas para la cola antes de iniciarla.");
                    return 0;
                }
                let preferences_warning = preferences::save_selected_languages(&languages).err();
                let mut items = state.queue_items.clone();
                let cancellation = Arc::new(AtomicBool::new(false));
                state.queue_cancel = Some(cancellation.clone());
                state.queue_ready = false;
                set_text(GetDlgItem(hwnd, IDC_QUEUE), "Cola en curso…");
                EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), 1);
                EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_URL), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_COPY), 0);
                EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
                let queue_status = preferences_warning
                    .map(|warning| format!("Procesando la cola. Aviso: {warning}"))
                    .unwrap_or_else(|| "Procesando un video a la vez. Puedes cancelar la cola.".into());
                set_text(GetDlgItem(hwnd, IDC_STATUS), &queue_status);
                let window = hwnd as isize;
                let (yt_dlp, deno) = tool_paths();
                thread::spawn(move || {
                    let executable = yt_dlp.filter(|path| path.exists());
                    let runtime = deno.filter(|path| path.exists());
                    queue::run(
                        &mut items,
                        &cancellation,
                        |url, cancel| transcript::fetch_cancellable(url, &languages, executable.as_deref(), runtime.as_deref(), cancel),
                        |snapshot| {
                            let payload = Box::into_raw(Box::new(snapshot.to_vec()));
                            if unsafe { PostMessageW(window as Hwnd, WM_APP_QUEUE_UPDATE, 0, payload as Lparam) } == 0 {
                                unsafe { drop(Box::from_raw(payload)); }
                            }
                        },
                    );
                    let payload = Box::into_raw(Box::new(items));
                    if unsafe { PostMessageW(window as Hwnd, WM_APP_QUEUE_DONE, 0, payload as Lparam) } == 0 {
                        unsafe { drop(Box::from_raw(payload)); }
                    }
                });
            } else if id == IDC_CANCEL_QUEUE {
                let state = app_state(hwnd);
                if let Some(cancellation) = &state.queue_cancel {
                    cancellation.store(true, Ordering::Release);
                    EnableWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), 0);
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Cancelando la solicitud activa y el resto de la cola…");
                }
            } else if id == IDC_SAVE {
                let edit = GetDlgItem(hwnd, IDC_TEXT);
                let length = GetWindowTextLengthW(edit).max(0) as usize;
                let mut text_buffer = vec![0u16; length + 1];
                GetWindowTextW(edit, text_buffer.as_mut_ptr(), text_buffer.len() as i32);
                let text = String::from_utf16_lossy(&text_buffer[..length]);
                if text.trim().is_empty() {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "No hay texto para guardar.");
                    return 0;
                }
                let input = GetDlgItem(hwnd, IDC_URL);
                let url_length = GetWindowTextLengthW(input).max(0) as usize;
                let mut url_buffer = vec![0u16; url_length + 1];
                GetWindowTextW(input, url_buffer.as_mut_ptr(), url_buffer.len() as i32);
                let url = String::from_utf16_lossy(&url_buffer[..url_length]);
                let suggested = transcript::video_id_from_url(&url)
                    .map(|id| format!("transcript-{id}.txt"))
                    .unwrap_or_else(|| "transcript.txt".into());
                match save_dialog(hwnd, &suggested) {
                    Ok(None) => {}
                    Err(error) => set_text(GetDlgItem(hwnd, IDC_STATUS), &format!("! {error}")),
                    Ok(Some(path)) => match export::write_transcript(&path, &text) {
                        Ok(()) => set_text(GetDlgItem(hwnd, IDC_STATUS), &format!("✓ Guardado en {}", path.display())),
                        Err(error) => set_text(GetDlgItem(hwnd, IDC_STATUS), &format!("! No pude guardar en {}: {error}", path.display())),
                    },
                }
            } else if id == IDC_COPY {
                let edit = GetDlgItem(hwnd, IDC_TEXT);
                let length = GetWindowTextLengthW(edit).max(0) as usize;
                if length == 0 {
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "Todavía no hay texto para copiar.");
                    return 0;
                }
                let mut text = vec![0u16; length + 1];
                GetWindowTextW(edit, text.as_mut_ptr(), text.len() as i32);
                if OpenClipboard(hwnd) != 0 {
                    EmptyClipboard();
                    let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * mem::size_of::<u16>());
                    if !memory.is_null() {
                        let target = GlobalLock(memory) as *mut u16;
                        if !target.is_null() {
                            ptr::copy_nonoverlapping(text.as_ptr(), target, text.len());
                            GlobalUnlock(memory);
                            SetClipboardData(CF_UNICODETEXT, memory);
                            set_text(GetDlgItem(hwnd, IDC_STATUS), "Texto copiado al portapapeles.");
                        }
                    }
                    CloseClipboard();
                }
            }
            0
        }
        WM_APP_RESULT => {
            EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_URL), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 1);
            let result = Box::from_raw(lparam as *mut Result<String, String>);
            match *result {
                Ok(text) => {
                    let has_text = !text.trim().is_empty();
                    SendMessageW(GetDlgItem(hwnd, IDC_TEXT), EM_SETSEL, 0, -1);
                    let wide_text = wide(&text);
                    SendMessageW(GetDlgItem(hwnd, IDC_TEXT), EM_REPLACESEL, 1, wide_text.as_ptr() as Lparam);
                    EnableWindow(GetDlgItem(hwnd, IDC_COPY), 1);
                    EnableWindow(GetDlgItem(hwnd, IDC_SAVE), if has_text { 1 } else { 0 });
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "✓ Subtítulos listos. Ya puedes copiarlos.");
                }
                Err(error) => {
                    EnableWindow(GetDlgItem(hwnd, IDC_COPY), 0);
                    EnableWindow(GetDlgItem(hwnd, IDC_SAVE), 0);
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "! No se pudo obtener el texto. Detalle en el resultado.");
                    SendMessageW(GetDlgItem(hwnd, IDC_TEXT), EM_SETSEL, 0, -1);
                    set_text(GetDlgItem(hwnd, IDC_TEXT), &error);
                }
            }
            0
        }
        WM_APP_QUEUE_UPDATE => {
            let snapshot = Box::from_raw(lparam as *mut Vec<queue::QueueItem>);
            let state = app_state(hwnd);
            state.queue_items = *snapshot;
            set_text(GetDlgItem(hwnd, IDC_TEXT), &queue::render(&state.queue_items));
            0
        }
        WM_APP_QUEUE_DONE => {
            let items = Box::from_raw(lparam as *mut Vec<queue::QueueItem>);
            let state = app_state(hwnd);
            state.queue_items = *items;
            state.queue_cancel = None;
            set_text(GetDlgItem(hwnd, IDC_TEXT), &queue::render(&state.queue_items));
            set_text(GetDlgItem(hwnd, IDC_QUEUE), "Preparar cola");
            EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_CANCEL_QUEUE), 0);
            EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_URL), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_FILTER), if state.tracks.is_empty() { 0 } else { 1 });
            let has_result = state.queue_items.iter().any(|item| item.result.is_some());
            EnableWindow(GetDlgItem(hwnd, IDC_COPY), if has_result { 1 } else { 0 });
            EnableWindow(GetDlgItem(hwnd, IDC_SAVE), if has_result { 1 } else { 0 });
            let cancelled = state.queue_items.iter().any(|item| item.status == queue::QueueStatus::Cancelled);
            set_text(
                GetDlgItem(hwnd, IDC_STATUS),
                if cancelled { "Cola cancelada. Se conservaron los resultados completados." }
                else { "Cola terminada. Revisa el estado de cada video en el resultado." },
            );
            0
        }
        WM_APP_TRACKS => {
            EnableWindow(GetDlgItem(hwnd, IDC_DISCOVER), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_QUEUE), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_URL), 1);
            EnableWindow(GetDlgItem(hwnd, IDC_TRACKS), 1);
            let result = Box::from_raw(lparam as *mut Result<Vec<transcript::SubtitleTrack>, String>);
            let list = GetDlgItem(hwnd, IDC_TRACKS);
            SendMessageW(list, LB_RESETCONTENT, 0, 0);
            match *result {
                Ok(tracks) => {
                    let offered = tracks.iter().map(|track| track.code.clone()).collect::<Vec<_>>();
                    let selected = preferences::selected_track_indices(&offered, &preferences::load_selected_languages());
                    let state = app_state(hwnd);
                    state.tracks = tracks;
                    state.selected_tracks = selected
                        .into_iter()
                        .filter_map(|index| state.tracks.get(index))
                        .map(track_filter::identity)
                        .collect();
                    let visible_count = render_tracks(hwnd, state);
                    EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 1);
                    if visible_count == 0 {
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "No hay pistas coincidentes. Borra el filtro para ver todas.");
                    } else if app_state(hwnd).multi_input {
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "Selecciona idiomas para todos los videos y prepara la cola.");
                    } else {
                        set_text(GetDlgItem(hwnd, IDC_STATUS), "✓ Idiomas listos. Mantén Ctrl para elegir más de uno.");
                    }
                    EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 1);
                    set_text(GetDlgItem(hwnd, IDC_TEXT), "Selecciona las pistas que quieras obtener y pulsa «Obtener texto».");
                }
                Err(error) => {
                    let state = app_state(hwnd);
                    state.tracks.clear();
                    state.selected_tracks.clear();
                    EnableWindow(GetDlgItem(hwnd, IDC_FILTER), 0);
                    EnableWindow(GetDlgItem(hwnd, IDC_FETCH), 0);
                    set_text(GetDlgItem(hwnd, IDC_STATUS), "! No se pudieron consultar los idiomas. Detalle en el resultado.");
                    SendMessageW(GetDlgItem(hwnd, IDC_TEXT), EM_SETSEL, 0, -1);
                    set_text(GetDlgItem(hwnd, IDC_TEXT), &error);
                }
            }
            0
        }
        WM_DESTROY => {
            let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !state.is_null() {
                if let Some(cancellation) = &(*state).queue_cancel {
                    cancellation.store(true, Ordering::Release);
                }
                drop(Box::from_raw(state));
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn tool_paths() -> (Option<std::path::PathBuf>, Option<std::path::PathBuf>) {
    let app_dir = std::env::current_exe().ok().and_then(|path| path.parent().map(|p| p.to_path_buf()));
    let yt_dlp = app_dir.as_ref().map(|dir| dir.join("yt-dlp.exe"));
    let deno = app_dir.as_ref().map(|dir| dir.join("deno.exe"));
    (yt_dlp.filter(|path| path.exists()), deno.filter(|path| path.exists()))
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide("TextoYoutubeWindow");
        let title = wide("Texto de YouTube");
        let class = WndClassW {
            style: 0,
            wnd_proc: Some(window_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: ptr::null_mut(),
            cursor: ptr::null_mut(),
            background: 6usize as Hwnd,
            menu_name: ptr::null(),
            class_name: class_name.as_ptr(),
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(0, class_name.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW,
            100, 100, 880, 900, ptr::null_mut(), ptr::null_mut(), instance, ptr::null_mut());
        if hwnd.is_null() { return; }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg: Msg = mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
