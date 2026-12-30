//! Optional GTK3 indicator for Waybar. Neither the background helper nor a
//! machine without a StatusNotifier host needs an AppIndicator installation.
use super::{Rc, Ui};
use gtk::{
    gio,
    glib::{self, variant::ToVariant},
    prelude::*,
};
use std::ffi::{c_char, c_int, c_void};

fn has_watcher() -> bool {
    let Ok(conn) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    conn.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&("org.kde.StatusNotifierWatcher",).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        500,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|answer| answer.get::<(bool,)>())
        == Some((true,))
}

pub(super) fn install(ui: &Rc<Ui>, app: &gtk::Application) -> bool {
    if !has_watcher() {
        return false;
    }
    type New = unsafe extern "C" fn(*const c_char, *const c_char, c_int) -> *mut c_void;
    type SetMenu = unsafe extern "C" fn(*mut c_void, *mut c_void);
    type Status = unsafe extern "C" fn(*mut c_void, c_int);
    // Both libraries export the same GTK3 ABI. Keep the module loaded for the
    // lifetime of GTK as it registers permanent GTypes. All calls on main loop.
    let (indicator, set_status, set_menu) = unsafe {
        let Some(lib) = [c"libayatana-appindicator3.so.1", c"libappindicator3.so.1"]
            .into_iter()
            .map(|name| libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL))
            .find(|lib| !lib.is_null())
        else {
            return false;
        };
        let new = libc::dlsym(lib, c"app_indicator_new".as_ptr());
        let menu = libc::dlsym(lib, c"app_indicator_set_menu".as_ptr());
        let status = libc::dlsym(lib, c"app_indicator_set_status".as_ptr());
        if new.is_null() || menu.is_null() || status.is_null() {
            return false;
        }
        let new = std::mem::transmute::<*mut c_void, New>(new);
        let indicator = new(c"quietframe".as_ptr(), c"quietframe".as_ptr(), 0);
        if indicator.is_null() {
            return false;
        }
        (
            indicator,
            std::mem::transmute::<*mut c_void, Status>(status),
            std::mem::transmute::<*mut c_void, SetMenu>(menu),
        )
    };
    let menu = gtk::Menu::new();
    for (name, page) in [
        ("Открыть QuietFrame", 0),
        ("Интервал и питание", 2),
        ("Журнал", 3),
    ] {
        let item = gtk::MenuItem::with_label(name);
        let s = ui.clone();
        item.connect_activate(move |_| {
            s.restore();
            s.tab(page);
        });
        menu.append(&item);
    }
    let copy = gtk::MenuItem::with_label("Копировать файл журнала");
    let weak = Rc::downgrade(ui);
    copy.connect_activate(move |_| {
        if let Some(s) = weak.upgrade() {
            s.copy_log();
        }
    });
    menu.append(&copy);
    menu.append(&gtk::SeparatorMenuItem::new());
    let show = gtk::MenuItem::with_label("Рабочий стол…");
    let s = ui.clone();
    show.connect_activate(move |_| {
        s.restore();
        if let Err(e) = s.select_target(true) {
            s.dialog(&format!("{e:#}"), false);
        }
    });
    menu.append(&show);
    let next = gtk::MenuItem::with_label("Следующее фото");
    let s = ui.clone();
    next.connect_activate(move |_| s.skip_photo());
    menu.append(&next);
    let stop = gtk::MenuItem::with_label("Отключить обои");
    let s = ui.clone();
    stop.connect_activate(move |_| {
        if let Err(e) = s.toggle_desktop(false) {
            s.dialog(&format!("{e:#}"), false);
        }
    });
    menu.append(&stop);
    ui.tray_actions.replace(vec![next, stop]);
    menu.append(&gtk::SeparatorMenuItem::new());
    let exit = gtk::MenuItem::with_label("Закрыть приложение");
    let s = ui.clone();
    let weak = app.downgrade();
    exit.connect_activate(move |_| {
        if let Some(app) = weak.upgrade() {
            if s.can_quit() {
                app.quit();
            }
        }
    });
    menu.append(&exit);
    menu.show_all();
    unsafe {
        set_menu(indicator, menu.as_ptr().cast());
        set_status(indicator, 1);
    }
    app.connect_shutdown(move |_| unsafe {
        set_status(indicator, 0);
        glib::gobject_ffi::g_object_unref(indicator.cast());
    });
    true
}
