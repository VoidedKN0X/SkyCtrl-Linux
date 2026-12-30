// SPDX-License-Identifier: GPL-3.0-only
//! Places: "Current location" (only when you allow it), then your places in your order, each with its
//! weather now; add places by searching, rename, reorder or remove them.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::data::places::{self, Place};
use crate::data::prefs;
use crate::i18n::{f, t};
use crate::ui::window::Window;
use crate::ui::{home, sky, widgets};
use crate::{rt, units, weather};

pub fn tab(win: &Window) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let add = widgets::square_button("list-add-symbolic", t("Add a place"), {
        let w = win.clone();
        move |_| open_search(&w)
    });
    outer.append(&home::top_row(win, &[add.upcast()]));
    outer.append(&widgets::tab_title(t("Places")));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_margin_bottom(widgets::BOTTOM_CLEARANCE);
    outer.append(&widgets::scroll(&body));
    let draw: Rc<dyn Fn()> = {
        let (w, b) = (win.clone(), body.clone());
        Rc::new(move || {
            widgets::clear(&b);
            render(&w, &b);
        })
    };
    let fill = move || widgets::after_menu(&draw);
    fill();
    let f2 = fill.clone();
    places::watch(&body, move || f2());
    let f2 = fill.clone();
    weather::watch(&body, move |_| f2());
    prefs::watch(&body, move |_| fill());
    // Every place's weather now, refreshed when it's old (when you look at the list).
    let b = body.clone();
    body.connect_map(move |_| {
        for p in places::get().places {
            weather::refresh(&p.id, false, |_| {});
        }
        let _ = &b;
    });
    outer.upcast()
}

/// Turns "Current location" on after asking, or off.
pub fn set_location(win: &Window, on: bool, after: impl Fn(bool) + 'static) {
    if !on {
        prefs::update(|p| p.use_location = false);
        places::set_here(false);
        after(false);
        return;
    }
    let d = adw::AlertDialog::new(
        Some(t("Use your location?")),
        Some(t("When it refreshes \"Current location\", SkyCtrl asks the phone's location service where you are, rounds it to about 100 m and sends it to the weather services, like any place you add. It isn't kept anywhere else or shared. The phone may ask you once to allow it.")),
    );
    d.add_responses(&[("cancel", t("Not now")), ("ok", t("Allow"))]);
    d.connect_map(|d| crate::ui::widgets::whole_buttons(d.upcast_ref()));
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("ok"));
    d.set_close_response("cancel");
    let after = Rc::new(after);
    let w = win.clone();
    d.connect_response(None, move |_, r| {
        if r != "ok" {
            after(false);
            return;
        }
        prefs::update(|p| p.use_location = true);
        places::set_here(true);
        places::select(places::HERE);
        let w2 = w.clone();
        weather::refresh(places::HERE, true, move |ok| {
            if !ok {
                if let Some(e) = weather::state(places::HERE).error {
                    w2.toast(&e);
                }
            }
        });
        after(true);
    });
    d.present(Some(win.widget()));
}

fn render(win: &Window, body: &gtk::Box) {
    let p = prefs::load();
    let g = widgets::Group::new(None).with_footer(t("Off until you turn it on. SkyCtrl only looks where you are when it refreshes this place."));
    let w = win.clone();
    let sw = widgets::switch_row(t("Current location"), Some(t("Weather where you are, from the phone's location service")), Some("sky-near-me-symbolic"), p.use_location, move |on| {
        if on == prefs::load().use_location {
            return;
        }
        set_location(&w, on, |_| {});
    });
    g.add(&sw);
    // Turned back off when you say "Not now".
    prefs::watch(&sw, {
        let sw = sw.clone();
        move |p| {
            if sw.is_active() != p.use_location {
                sw.set_active(p.use_location);
            }
        }
    });
    body.append(&g.root);

    let ps = places::get();
    let why = why_missing();
    if let Some(why) = why {
        body.append(&missing_page(win, why));
    }
    if ps.places.is_empty() {
        if why.is_some() {
            return;
        }
        let w = win.clone();
        body.append(&widgets::empty_with_button("mark-location-symbolic", t("No places yet"), Some(t("Search for a city, a town or a village anywhere in the world.")), t("Add a place"), move || open_search(&w)));
        return;
    }
    let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    list.set_margin_start(20);
    list.set_margin_end(20);
    list.set_margin_top(12);
    let count = ps.places.len();
    for (i, place) in ps.places.iter().enumerate() {
        list.append(&place_card(win, place, place.id == ps.selected, i, count));
    }
    body.append(&list);
    let w = win.clone();
    let add = widgets::secondary(t("Add a place"), Some("list-add-symbolic"), move |_| open_search(&w));
    add.set_margin_start(20);
    add.set_margin_end(20);
    add.set_margin_top(12);
    body.append(&add);
}

/// Says [why]. What can't come back by itself can be added again from here.
pub fn missing_page(win: &Window, why: &str) -> adw::StatusPage {
    let (icon, title) = ("mark-location-symbolic", t("Your places can't be shown"));
    if places::locked() {
        return widgets::empty(icon, title, Some(why));
    }
    let w = win.clone();
    widgets::empty_with_button(icon, title, Some(why), t("Add a place"), move || open_search(&w))
}

/// Why your places aren't (all) in the list, when that isn't because you added none.
pub fn why_missing() -> Option<&'static str> {
    if places::locked() || places::get().places.is_empty() { crate::ui::backup_whole::why_empty(&places::path(), places::silent()) } else { None }
}

fn place_card(win: &Window, place: &Place, selected: bool, index: usize, count: usize) -> gtk::Widget {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let st = weather::state(&place.id);
    let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
    names.set_hexpand(true);
    names.set_valign(gtk::Align::Center);
    let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    if place.is_here() {
        title_row.append(&gtk::Image::builder().icon_name("sky-near-me-symbolic").css_classes(["accent-icon"]).build());
    }
    let title = gtk::Label::builder().label(place.title()).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["place-name"]).build();
    title_row.append(&title);
    names.append(&title_row);
    let sub = match (&st.forecast, &st.error) {
        (Some(fc), _) => {
            let now = crate::time::now();
            let mut s = fc.current.cond.name().to_string();
            if let Some(d) = fc.today(now) {
                s.push_str(&format!(" · {} / {}", units::temp(d.max), units::temp(d.min)));
            }
            if !fc.active_alerts(now).is_empty() {
                s.push_str(" · ⚠");
            }
            s
        }
        (None, Some(e)) => e.clone(),
        _ => place.subtitle(),
    };
    names.append(&gtk::Label::builder().label(sub).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
    if !place.is_here() && place.nickname.is_some() {
        names.append(&gtk::Label::builder().label(place.name.clone()).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["tile-sub"]).build());
    }
    if let Some(fc) = &st.forecast {
        row.append(&sky::icon(fc.current.cond, fc.current.day, 40));
    } else {
        let i = gtk::Image::builder().icon_name("mark-location-symbolic").pixel_size(24).css_classes(["muted"]).build();
        i.set_size_request(40, 40);
        row.append(&i);
    }
    row.append(&names);
    if let Some(fc) = &st.forecast {
        row.append(&gtk::Label::builder().label(units::temp(fc.current.temp)).css_classes(["place-temp"]).build());
    }
    let id = place.id.clone();
    let w = win.clone();
    let b = widgets::row_button(&row, move || {
        places::select(&id);
        w.select_tab("today");
    });
    b.set_hexpand(true);
    let outer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    outer.append(&b);
    // ⋮ menu.
    let mut items: Vec<(String, bool, Rc<dyn Fn()>)> = vec![];
    if !place.is_here() {
        let (w, p) = (win.clone(), place.clone());
        items.push((t("Rename").into(), false, Rc::new(move || rename(&w, &p))));
        if index > 0 && !places::get().places.get(index - 1).is_some_and(|x| x.is_here()) {
            let id = place.id.clone();
            items.push((t("Move up").into(), false, Rc::new(move || places::shift(&id, -1))));
        }
        if index + 1 < count {
            let id = place.id.clone();
            items.push((t("Move down").into(), false, Rc::new(move || places::shift(&id, 1))));
        }
    }
    {
        let id = place.id.clone();
        let is_notify = prefs::load().notify_place == place.id;
        if !is_notify {
            items.push((t("Use for notifications").into(), false, Rc::new(move || {
                let id = id.clone();
                prefs::update(|p| p.notify_place = id);
            })));
        }
    }
    if place.is_here() {
        let w = win.clone();
        items.push((t("Turn off current location").into(), true, Rc::new(move || set_location(&w, false, |_| {}))));
    } else {
        let (w, p) = (win.clone(), place.clone());
        items.push((t("Remove").into(), true, Rc::new(move || {
            let id = p.id.clone();
            widgets::confirm(&w, &f("Remove {place}?", &[("place", &p.title())]), None, t("Remove"), true, move || places::remove(&id));
        })));
    }
    outer.append(&widgets::menu_button(items));
    let c = widgets::card(&outer, false);
    c.add_css_class("place-card");
    // A long word of the name gets smaller letters before it breaks. (40: the list's margins; the rest of the card counts as is.)
    let card = c.downgrade();
    crate::ui::fit::when_sized(&title, move |l, width| {
        let Some(card) = card.upgrade() else { return };
        let wide = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).0;
        let temp = l.parent().and_then(|r| r.parent()).map_or(0, |names| wide(&names));
        widgets::word_fits(l, width - 40 - (wide(card.upcast_ref()) - temp));
    });
    if selected {
        c.add_css_class("selected");
    }
    c.upcast()
}

fn rename(win: &Window, place: &Place) {
    let id = place.id.clone();
    widgets::prompt(win, t("Rename"), Some(&f("Your own name for {place}, like \"Home\". Leave it empty for the real name.", &[("place", &place.name)])), place.nickname.as_deref().unwrap_or(""), &place.name, t("Save"), gtk::InputPurpose::FreeForm, move |s| {
        places::set_nickname(&id, Some(s.trim().chars().take(60).collect()));
    });
}

/// Search for a place by name and add it.
pub fn open_search(win: &Window) {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let entry = gtk::SearchEntry::builder().placeholder_text(t("City, town or village")).margin_start(20).margin_end(20).margin_top(8).build();
    crate::ui::hint::fits(&entry);
    body.append(&entry);
    let results = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let status = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["tile-sub"]).margin_start(36).margin_end(36).label(t("Type at least two letters. Places come from GeoNames through Open-Meteo.")).build();
    body.append(&status);
    let card = widgets::card(&results, false);
    card.set_margin_start(20);
    card.set_margin_end(20);
    card.set_visible(false);
    body.append(&card);
    let (page, _) = widgets::page(t("Add a place"), &widgets::scroll(&body));
    let generation = Rc::new(RefCell::new(0u64));
    let search = {
        let (w, results, status, card, generation) = (win.clone(), results.clone(), status.clone(), card.clone(), generation.clone());
        move |q: String| {
            let q = q.trim().to_string();
            *generation.borrow_mut() += 1;
            let gen_now = *generation.borrow();
            if q.chars().count() < 2 {
                widgets::clear(&results);
                card.set_visible(false);
                status.set_label(t("Type at least two letters. Places come from GeoNames through Open-Meteo."));
                return;
            }
            status.set_label(t("Searching…"));
            let (w, results, status, card, generation) = (w.clone(), results.clone(), status.clone(), card.clone(), generation.clone());
            rt::spawn_local(async move {
                let lang = crate::i18n::language();
                let r = rt::run(async move { crate::api::geocode::search(q, lang).await }).await;
                if *generation.borrow() != gen_now {
                    return;
                }
                widgets::clear(&results);
                match r {
                    Ok(list) if list.is_empty() => {
                        card.set_visible(false);
                        status.set_label(t("No places found. Try another spelling, or the name in the local language."));
                    }
                    Ok(list) => {
                        status.set_label("");
                        card.set_visible(true);
                        for p in list {
                            let row = widgets::nav_row(&p.name, Some(&p.subtitle()), Some("mark-location-symbolic"), {
                                let (w, p) = (w.clone(), p.clone());
                                move || {
                                    let ok = places::add(p.clone());
                                    w.pop_to_root();
                                    w.select_tab("today");
                                    if ok {
                                        w.toast(&f("Added {place}", &[("place", &p.name)]));
                                        // (Only in memory until then.)
                                        if places::locked() {
                                            w.toast(t("Saved as soon as this phone's keyring answers. Leave SkyCtrl open until then."));
                                        }
                                    }
                                }
                            });
                            let lb = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list", "flat-list"]).build();
                            lb.append(&row);
                            results.append(&lb);
                        }
                    }
                    Err(e) => {
                        card.set_visible(false);
                        status.set_label(&crate::api::humanize(&e));
                    }
                }
            });
        }
    };
    // Searches a moment after you stop typing.
    entry.set_search_delay(400);
    let s2 = search.clone();
    entry.connect_search_changed(move |e| s2(e.text().to_string()));
    entry.connect_activate(move |e| search(e.text().to_string()));
    // (Not before: the page takes the focus itself when it has come in.)
    let e = entry.downgrade();
    page.connect_shown(move |_| {
        if let Some(e) = e.upgrade() {
            e.grab_focus();
        }
    });
    win.push(&page);
    // For tests: SKYCTRL_SEARCH=Gent fills the search field.
    if let Ok(q) = hook!("SKYCTRL_SEARCH") {
        entry.set_text(&q);
    }
}
