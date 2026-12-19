//! WhatsLinux — WhatsApp Web en una ventana ligera (WebKitGTK vía wry).
//! Uso personal. Una sola instancia; al cerrar la ventana se esconde en la bandeja.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;

use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::unix::WindowExtUnix;
use tao::window::{Icon as WinIcon, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIco, TrayIconBuilder};
use webkit2gtk::{
    CacheModel, NotificationExt, SettingsExt, WebContextExt, WebViewExt,
};
use wry::{
    NewWindowResponse, PermissionKind, PermissionResponse, WebContext, WebViewBuilder,
    WebViewBuilderExtUnix, WebViewExtUnix,
};

const URL: &str = "https://web.whatsapp.com/";
const APP: &str = "WhatsLinux";

#[derive(Debug)]
enum Ev {
    Show,          // otra instancia pidió mostrar la ventana
    Toggle,        // menú de la bandeja
    Reload,
    Quit,
    NotifClicked(u64),
    NotifClosed(u64), // expiró o se descartó en el escritorio
    Title(String),    // título de la página -> contador de no leídos
    Revisar,
    NotifNueva,       // sonar si la ventana está escondida (el modo ahorro pausa el audio de la página)          // cada 5 min: ¿reciclar la página para soltar RAM?
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap()).join(".local/share"));
    base.join("whatslinux")
}

fn socket_path() -> PathBuf {
    let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    rt.join("whatslinux.sock")
}

/// Si ya hay una instancia, le pide que se muestre y devuelve None.
/// Some(None) = somos la única instancia pero sin socket (seguimos igual).
fn single_instance() -> Option<Option<UnixListener>> {
    let p = socket_path();
    if let Ok(mut s) = UnixStream::connect(&p) {
        let _ = s.write_all(b"show");
        return None;
    }
    let _ = std::fs::remove_file(&p);
    match UnixListener::bind(&p) {
        Ok(l) => Some(Some(l)),
        Err(e) => {
            eprintln!("aviso: sin instancia única ({e})");
            Some(None)
        }
    }
}

/// Icono dibujado a mano: círculo verde con "burbuja" blanca; punto rojo si hay no leídos.
fn icon_rgba(size: u32, unread: bool) -> Vec<u8> {
    let mut px = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let (cx, cy, r) = (s / 2.0, s / 2.0, s / 2.0 - 1.0);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let i = ((y * size + x) * 4) as usize;
            let a = (r - d + 0.5).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            // anillo blanco interior (la "burbuja")
            let ring = (d - r * 0.55).abs() < r * 0.09;
            let (cr, cg, cb) = if ring { (255, 255, 255) } else { (37, 211, 102) };
            px[i..i + 4].copy_from_slice(&[cr, cg, cb, (a * 255.0) as u8]);
            if unread {
                let (dx, dy) = (fx - s * 0.78, fy - s * 0.22);
                if (dx * dx + dy * dy).sqrt() < s * 0.22 {
                    px[i..i + 4].copy_from_slice(&[230, 40, 40, 255]);
                }
            }
        }
    }
    px
}

fn tray_icon(unread: bool) -> TrayIco {
    TrayIco::from_rgba(icon_rgba(64, unread), 64, 64).unwrap()
}

/// "(3) WhatsApp" -> 3
fn unread_from_title(t: &str) -> u32 {
    t.strip_prefix('(')
        .and_then(|r| r.split_once(')'))
        .and_then(|(n, _)| n.trim().parse().ok())
        .unwrap_or(0)
}

fn is_wa_host(h: &str) -> bool {
    ["whatsapp.com", "whatsapp.net"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

/// ¿Se puede navegar a esta URL dentro de la app?
fn is_whatsapp(url: &str) -> bool {
    if url == "about:blank" {
        return true;
    }
    let Ok(u) = url::Url::parse(url) else { return false };
    match u.scheme() {
        "https" => u.host_str().is_some_and(is_wa_host),
        // blob: creados por la propia página de WhatsApp
        "blob" => url::Url::parse(u.path()).ok().and_then(|i| i.host_str().map(is_wa_host)).unwrap_or(false),
        _ => false,
    }
}

/// Solo http(s) y mailto salen al navegador / correo; el resto se ignora.
fn open_external(url: &str) {
    let ok = url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "mailto"));
    if ok {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// RAM real (PSS) de este proceso y todos sus hijos (procesos de WebKit), en MB.
fn ram_total_mb() -> u64 {
    fn arbol(pid: u32, v: &mut Vec<u32>) {
        v.push(pid);
        if let Ok(rd) = std::fs::read_dir(format!("/proc/{pid}/task")) {
            for t in rd.flatten() {
                if let Ok(c) = std::fs::read_to_string(t.path().join("children")) {
                    for h in c.split_whitespace().filter_map(|x| x.parse().ok()) {
                        arbol(h, v);
                    }
                }
            }
        }
    }
    let mut v = Vec::new();
    arbol(std::process::id(), &mut v);
    v.iter()
        .filter_map(|p| std::fs::read_to_string(format!("/proc/{p}/smaps_rollup")).ok())
        .filter_map(|s| s.lines().find(|l| l.starts_with("Pss:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()))
        .sum::<u64>()
        / 1024
}

fn notify_simple(title: &str, body: &str) {
    let _ = notify_rust::Notification::new().appname(APP).summary(title).body(body).icon("whatslinux").show();
}

fn main() -> wry::Result<()> {
    // Ajustes medidos (2026-12-18): 1,5 GB/11 % -> 860 MB/9 % de CPU.
    // Se heredan a los procesos de WebKit; se pueden cambiar desde fuera.
    for (k, v) in [("WL_MEM_LIMIT_MB", "800"), ("JSC_useFTLJIT", "false")] {
        if std::env::var_os(k).is_none() {
            // SAFETY: al inicio de main, antes de crear cualquier hilo.
            unsafe { std::env::set_var(k, v) };
        }
    }
    if let Some(cmd) = std::env::args().nth(1).filter(|a| a == "--alternar") {
        let _ = cmd;
        if let Ok(mut s) = UnixStream::connect(socket_path()) {
            let _ = s.write_all(b"toggle");
        }
        return Ok(());
    }
    let Some(listener) = single_instance() else {
        return Ok(());
    };

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Otras instancias -> Show
    if let Some(listener) = listener {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let mut buf = [0u8; 8];
                let n = (&s).read(&mut buf).unwrap_or(0);
                let ev = if &buf[..n] == b"toggle" { Ev::Toggle } else { Ev::Show };
                let _ = proxy.send_event(ev);
            }
        });
    }

    // Cierre limpio con SIGTERM/SIGINT (apagado, pkill): deja a WebKit cerrar sus bases de datos
    {
        let proxy = proxy.clone();
        if let Ok(mut sigs) = signal_hook::iterator::Signals::new([signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT]) {
            std::thread::spawn(move || {
                if sigs.forever().next().is_some() {
                    let _ = proxy.send_event(Ev::Quit);
                }
            });
        }
    }

    let window = WindowBuilder::new()
        .with_title(APP)
        .with_inner_size(tao::dpi::LogicalSize::new(1100.0, 760.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(480.0, 400.0))
        .with_window_icon(WinIcon::from_rgba(icon_rgba(128, false), 128, 128).ok())
        .build(&event_loop)
        .expect("no se pudo crear la ventana");

    // Perfil persistente (cookies, IndexedDB -> el QR solo una vez)
    let mut ctx = WebContext::new(Some(data_dir()));

    let downloads_done = |_: String, path: Option<PathBuf>, ok: bool| {
        if ok {
            if let Some(p) = path {
                notify_simple("Descarga completada", &p.display().to_string());
            }
        }
    };

    let title_proxy = proxy.clone();
    let builder = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(URL)
        .with_devtools(false)
        .with_permission_handler(|kind| match kind {
            PermissionKind::Notifications | PermissionKind::Microphone => PermissionResponse::Allow,
            _ => PermissionResponse::Deny,
        })
        .with_navigation_handler(|url| {
            if is_whatsapp(&url) {
                true
            } else {
                open_external(&url);
                false
            }
        })
        .with_new_window_req_handler(|url, _| {
            open_external(&url);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| true) // ~/Descargas, sin sobrescribir
        .with_download_completed_handler(downloads_done)
        .with_initialization_script(if std::env::var("WL_AHORRO").as_deref() == Ok("0") {
            ""
        } else {
            include_str!("ahorro.js")
        })
        .with_initialization_script(if std::env::var_os("WL_VIS_DEBUG").is_some() {
            // solo informa del estado de visibilidad, nada de contenido
            concat!("document.addEventListener('visibilitychange', () => window.ipc.postMessage('vis:' + document.visibilityState));", include_str!("contadores.js"))
        } else {
            ""
        })
        .with_ipc_handler(|req| {
            let b = req.body();
            if b.starts_with("vis:") || b.starts_with("cnt:") {
                eprintln!("[visibilidad] {b}");
            }
        })
        .with_document_title_changed_handler(move |t| {
            let _ = title_proxy.send_event(Ev::Title(t));
        });

    let vbox = window.default_vbox().expect("sin vbox gtk");
    let webview = builder.build_gtk(vbox)?;

    // --- Ajustes de WebKitGTK para gastar lo mínimo ---
    let wk = webview.webview();
    if let Some(s) = WebViewExt::settings(&wk) {
        s.set_enable_page_cache(false);
        s.set_enable_developer_extras(false);
        s.set_enable_webrtc(false); // sin llamadas
        s.set_enable_media_stream(true); // micrófono para notas de voz
        s.set_enable_smooth_scrolling(false);
        s.set_enable_webgl(false); // WhatsApp no usa 3D
        // WebAudio mantiene un hilo de audio de GStreamer despierto todo el tiempo
        if std::env::var("WL_WEBAUDIO").as_deref() == Ok("0") {
            s.set_enable_webaudio(false);
        }
    }
    if let Some(c) = wk.context() {
        c.set_cache_model(CacheModel::DocumentViewer);
    }

    // --- Si el proceso de la página se cae (memoria, fallo), recargar solo ---
    wk.connect_web_process_terminated(|v, reason| {
        eprintln!("aviso: proceso web terminado ({reason:?}), recargando");
        v.reload();
    });

    // --- Notificaciones nativas (clic -> abre la ventana y el chat) ---
    let ultima_notif: Rc<RefCell<Option<std::time::Instant>>> = Rc::default();
    let notifs: Rc<RefCell<HashMap<u64, webkit2gtk::Notification>>> = Rc::default();
    {
        let notifs = notifs.clone();
        let ultima_notif = ultima_notif.clone();
        let proxy = proxy.clone();
        wk.connect_show_notification(move |_, n| {
            let id = n.id();
            *ultima_notif.borrow_mut() = Some(std::time::Instant::now());
            let _ = proxy.send_event(Ev::NotifNueva);
            eprintln!("[notif] {:?}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            notifs.borrow_mut().insert(id, n.clone());
            {
                let notifs = notifs.clone();
                n.connect_closed(move |n| {
                    notifs.borrow_mut().remove(&n.id());
                });
            }
            let title = n.title().map(|s| s.to_string()).unwrap_or_else(|| APP.into());
            let body = n.body().map(|s| s.to_string()).unwrap_or_default();
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                let h = notify_rust::Notification::new()
                    .appname(APP)
                    .summary(&title)
                    .body(&body)
                    .icon("whatslinux")
                    .action("default", "Abrir")
                    .show();
                let ev = match h {
                    Ok(h) => {
                        let mut ev = Ev::NotifClosed(id);
                        h.wait_for_action(|a| {
                            if a == "default" {
                                ev = Ev::NotifClicked(id);
                            }
                        });
                        ev
                    }
                    Err(_) => Ev::NotifClosed(id),
                };
                let _ = proxy.send_event(ev);
            });
            true
        });
    }

    // --- Bandeja ---
    let m_toggle = MenuItem::new("Mostrar / ocultar", true, None);
    let m_reload = MenuItem::new("Recargar", true, None);
    let m_quit = MenuItem::new("Salir", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&m_toggle, &m_reload, &PredefinedMenuItem::separator(), &m_quit]);
    let (id_toggle, id_reload, id_quit) = (m_toggle.id().clone(), m_reload.id().clone(), m_quit.id().clone());
    {
        let proxy: EventLoopProxy<Ev> = proxy.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let ev = if e.id == id_toggle {
                Ev::Toggle
            } else if e.id == id_reload {
                Ev::Reload
            } else if e.id == id_quit {
                Ev::Quit
            } else {
                return;
            };
            let _ = proxy.send_event(ev);
        })));
    }
    // Reciclaje: si lleva >= 20 min escondida y pasa de WL_RECICLAR_MB, recargar la página
    let reciclar_mb: u64 = std::env::var("WL_RECICLAR_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(1200);
    let reciclar_min: u64 = std::env::var("WL_RECICLAR_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let revisar_s: u64 = std::env::var("WL_REVISAR_S").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    let mut oculta_desde: Option<std::time::Instant> = None;
    let mut ultimo_reciclaje: Option<std::time::Instant> = None;
    {
        let proxy = proxy.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(revisar_s));
            if proxy.send_event(Ev::Revisar).is_err() {
                break;
            }
        });
    }
    let mut tray = None;
    let mut last_unread = u32::MAX;
    let start_hidden = std::env::args().any(|a| a == "--oculto");
    if start_hidden {
        window.set_visible(false);
        oculta_desde = Some(std::time::Instant::now());
    }

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu.clone()))
                    .with_tooltip(APP)
                    .with_title(APP)
                    .with_icon(tray_icon(false))
                    .build()
                    .map_err(|e| eprintln!("aviso: sin bandeja ({e}); cerrar la ventana saldrá"))
                    .ok();
                if tray.is_none() {
                    window.set_visible(true);
                    oculta_desde = None;
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if tray.is_some() {
                    window.set_visible(false); // a la bandeja, WhatsApp sigue vivo
                    oculta_desde = Some(std::time::Instant::now());
                } else {
                    let _ = std::fs::remove_file(socket_path());
                    *flow = ControlFlow::Exit; // sin bandeja no habría forma de volver
                }
            }
            Event::UserEvent(ev) => match ev {
                Ev::Show => {
                    oculta_desde = None;
                    window.set_visible(true);
                    window.set_focus();
                }
                Ev::Toggle => {
                    let v = !window.is_visible();
                    window.set_visible(v);
                    oculta_desde = if v { None } else { Some(std::time::Instant::now()) };
                    if v {
                        window.set_focus();
                    }
                }
                Ev::Reload => {
                    let _ = webview.reload();
                }
                Ev::Quit => {
                    let _ = std::fs::remove_file(socket_path());
                    *flow = ControlFlow::Exit;
                }
                Ev::NotifClicked(id) => {
                    oculta_desde = None;
                    window.set_visible(true);
                    window.set_focus();
                    if let Some(n) = notifs.borrow_mut().remove(&id) {
                        n.clicked();
                    }
                }
                Ev::NotifNueva => {
                    if !window.is_visible() && std::env::var("WL_AHORRO").as_deref() != Ok("0") {
                        let _ = std::process::Command::new("pw-play")
                            .arg("/usr/share/sounds/freedesktop/stereo/message-new-instant.oga")
                            .spawn();
                    }
                }
                Ev::Revisar => {
                    let escondida_min = oculta_desde.map(|t| t.elapsed().as_secs() / 60).unwrap_or(0);
                    let hace = |t: Option<std::time::Instant>| t.map(|t| t.elapsed().as_secs() / 60);
                    let tranquila = hace(*ultima_notif.borrow()).is_none_or(|m| m >= 10);
                    let ya_toca = hace(ultimo_reciclaje).is_none_or(|m| m >= 60);
                    if oculta_desde.is_some() && escondida_min >= reciclar_min && tranquila && ya_toca {
                        let mb = ram_total_mb();
                        if mb > reciclar_mb {
                            eprintln!("reciclando: {mb} MB > {reciclar_mb} MB, escondida {escondida_min} min");
                            let _ = webview.reload();
                            ultimo_reciclaje = Some(std::time::Instant::now());
                        }
                    }
                }
                Ev::NotifClosed(id) => {
                    if let Some(n) = notifs.borrow_mut().remove(&id) {
                        n.close();
                    }
                }
                Ev::Title(t) => {
                    let n = unread_from_title(&t);
                    if n != last_unread {
                        last_unread = n;
                        let label = if n > 0 { format!("{APP} ({n})") } else { APP.to_string() };
                        window.set_title(&label);
                        if let Some(tr) = &tray {
                            let _ = tr.set_icon(Some(tray_icon(n > 0)));
                            let _ = tr.set_tooltip(Some(&label));
                        }
                    }
                }
            },
            _ => {}
        }
    });
}
