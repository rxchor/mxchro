//! Composition root: the only place that assembles production storage, engine,
//! input hooks, ordered worker and the desktop interface.
use crate::{
    adapters::{
        CommandBus,
        settings::{self, SettingsBus},
        worker,
    },
    core::{
        managers::{Managers, macro_manager::MacroManager},
        persistence::{Persistence, settings::FileSettingsRepository},
        ports::{InputBackend, SettingsRepository},
    },
    view::{assets::AppAssets, i18n, theme, ui::MxchroApp},
};
#[cfg(windows)]
use crate::{
    core::ports::WindowIconBackend,
    infrastructure::{
        input::{capture::WindowsKeyCapture, hook::Hook, mapper::KeyMapper},
        window_icon::WindowsWindowIcon,
    },
};
#[cfg(target_os = "linux")]
use crate::{core::request::Request, infrastructure::input::linux::LinuxInput};
use gpui_kit::*;
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::{Arc, atomic::AtomicBool, mpsc};
use std::thread::JoinHandle;

fn start_backend<T>(
    input: Arc<dyn InputBackend>,
    install: impl FnOnce(Arc<MacroManager>, Arc<AtomicBool>) -> T + Send + 'static,
) -> (CommandBus, JoinHandle<()>) {
    let (requests, receiver) = mpsc::channel();
    let (sender, updates) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        // Database opening/loading and native assembly stay off the GPUI thread.
        let persistence = Persistence::new();
        let managers = Managers::new(input, persistence.repositories());
        let dirty = Arc::new(AtomicBool::new(false));
        let runtime = install(Arc::clone(&managers.macro_manager), Arc::clone(&dirty));
        worker::run(
            &managers.macro_manager,
            &managers.collection_manager,
            receiver,
            sender,
            &dirty,
        );
        drop(runtime);
        managers.macro_manager.clear_macros();
    });
    (CommandBus { requests, updates }, thread)
}

/// Initial preferences are read before GPUI starts; subsequent writes use a worker.
fn start_settings() -> SettingsBus {
    let repository = FileSettingsRepository::new(FileSettingsRepository::configured_path());
    let loaded = repository.load();
    let initial = loaded.as_ref().copied().unwrap_or_default();
    let load_error = loaded.err();
    let (requests, receiver) = mpsc::channel();
    let (sender, updates) = mpsc::channel();
    std::thread::spawn(move || settings::run(&repository, receiver, sender));
    SettingsBus {
        initial,
        load_error,
        requests,
        updates,
    }
}

pub fn run() {
    use std::sync::atomic::Ordering;

    dotenvy::dotenv().ok();
    env_logger::init();
    i18n::init();
    let settings = start_settings();
    #[cfg(windows)]
    let (capture, (commands, _backend_thread)) = {
        let input: Arc<dyn InputBackend> = Arc::new(KeyMapper::new());
        let capture = Arc::new(WindowsKeyCapture::new(input.clone()));
        let hook_capture = capture.clone();
        let backend = start_backend(input, move |manager, dirty| {
            Hook::install(manager, hook_capture, move || {
                dirty.store(true, Ordering::Release)
            });
        });
        (capture, backend)
    };
    #[cfg(target_os = "linux")]
    let (capture, status, (commands, backend_thread)) = {
        let input = Arc::new(LinuxInput::new());
        let capture = input.capture();
        let status = input.status();
        let backend = start_backend(input.clone(), move |manager, dirty| {
            input.start(manager, move || dirty.store(true, Ordering::Release))
        });
        (capture, status, backend)
    };
    #[cfg(target_os = "linux")]
    let shutdown = commands.requests.clone();
    #[cfg(target_os = "linux")]
    let icon = image::load_from_memory_with_format(
        include_bytes!(concat!(env!("OUT_DIR"), "/mxchro.png")),
        image::ImageFormat::Png,
    )
    .expect("Could not decode the embedded Linux application icon")
    .into_rgba8();
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            gpui_kit::open_window(
                WindowOptions {
                    // Wayland resolves this ID through mxchro.desktop; X11 also
                    // takes the embedded image directly.
                    #[cfg(target_os = "linux")]
                    app_id: Some("mxchro".into()),
                    #[cfg(target_os = "linux")]
                    icon: Some(Arc::new(icon)),
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(1160.), px(780.)),
                        cx,
                    ))),
                    window_min_size: Some(size(px(900.), px(600.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Mxchro".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    #[cfg(windows)]
                    let window_icon = match HasWindowHandle::window_handle(window)
                        .map(|handle| handle.as_raw())
                    {
                        Ok(RawWindowHandle::Win32(handle)) => {
                            capture.bind_window(handle.hwnd.get());
                            Some(Box::new(WindowsWindowIcon::new(handle.hwnd.get()))
                                as Box<dyn WindowIconBackend>)
                        }
                        other => {
                            log::warn!("Native window icon unavailable: {other:?}");
                            None
                        }
                    };
                    #[cfg(target_os = "linux")]
                    let window_icon = None;
                    #[cfg(target_os = "linux")]
                    capture.set_window_active(window.is_window_active());
                    cx.new(|cx| {
                        let app = MxchroApp::new(commands, settings, window_icon, window, cx)
                            .with_key_capture(capture);
                        #[cfg(target_os = "linux")]
                        let app = app.with_passive_input(status);
                        app
                    })
                },
            )
            .expect("Could not open the Mxchro window");
            log::info!("Mxchro window opened");
            cx.activate(true);
        });
    #[cfg(target_os = "linux")]
    {
        let _ = shutdown.send(Request::Shutdown);
        if backend_thread.join().is_err() {
            log::error!("The macro worker stopped unexpectedly");
        }
    }
}
