//! The preset in the header, and the list to choose another from. Under the presets stand the ways
//! to a file and back.

use egui::{Align2, Color32, Key, Rect, Response, Sense, Ui, vec2};
use zerosize_ui::text::ellipsize;
use zerosize_ui::{Icon, PopupList, Type, metrics};

use super::State;
use super::control::{Cx, label};
use super::files;
use crate::presets::{FACTORY, Factory};

const ARROW_W: f32 = 24.0;
const NAME_W: f32 = 200.0;
/// What stands under the presets.
const SAVE: &str = "SAVE FILE...";
const LOAD: &str = "LOAD FILE...";

pub fn show(ui: &mut Ui, cx: &Cx, st: &mut State) {
    let size = vec2(3.0 * ARROW_W + NAME_W, metrics::ROW_H);
    let (at, _) = ui.allocate_exact_size(size, Sense::hover());
    chooser(ui, cx, st, at);
}

fn load(cx: &Cx, factory: &Factory) {
    cx.params.apply(&cx.set, &factory.sound());
}

fn hot(cx: &Cx, resp: &Response) -> Color32 {
    if resp.hovered() { cx.skin.ink } else { cx.skin.ink_2() }
}

fn chooser(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect) {
    let name = cx.look.name.as_str();
    let own = FACTORY.iter().position(|f| f.name == name);
    let id = ui.scope_id().with("presets");
    let cell = |from: f32, w: f32| Rect::from_min_size(at.min + vec2(from, 0.0), vec2(w, at.height()));
    for (icon, x, way) in [(Icon::Left, 0.0, FACTORY.len() - 1), (Icon::Right, ARROW_W + NAME_W, 1)] {
        let cell = cell(x, ARROW_W);
        let resp = ui.interact(cell, id.with(way), Sense::click());
        icon.paint(ui.painter(), cell.center(), hot(cx, &resp));
        if resp.hovered() {
            st.info = "The preset before this one, or the next.";
        }
        if resp.clicked() {
            // From a sound of the user's own, both lead into the menu.
            let to = own.map_or(0, |i| (i + way) % FACTORY.len());
            load(cx, &FACTORY[to]);
        }
    }
    let middle = cell(ARROW_W, NAME_W);
    let mark = cell(2.0 * ARROW_W + NAME_W, ARROW_W);
    // One target: the arrow between them lies on top.
    let resp = ui.interact(middle, id.with("open"), Sense::click()).union(ui.interact(
        mark,
        id.with("mark"),
        Sense::click(),
    ));
    let short = ellipsize(ui.painter(), Type::VALUE_SM, &name.to_uppercase(), NAME_W);
    label(ui, middle.center(), Align2::CENTER_CENTER, &short, Type::VALUE_SM, cx.skin.ink);
    Icon::Down.paint(ui.painter(), mark.center(), hot(cx, &resp));
    if resp.hovered() || st.is_listing {
        st.info = own.map_or("Choose a preset from the list.", |i| FACTORY[i].about);
    }
    if resp.clicked() {
        st.is_listing = !st.is_listing;
    }
    if st.is_listing {
        st.is_listing = list(ui, cx, st, at, own);
    }
}

/// The presets, and the ways to a file. Returns whether the list stays open.
fn list(ui: &mut Ui, cx: &Cx, st: &mut State, at: Rect, own: Option<usize>) -> bool {
    let mut names: Vec<&str> = FACTORY.iter().map(|f| f.name).collect();
    names.extend([SAVE, LOAD]);
    let id = ui.scope_id().with("preset-list");
    let list = PopupList::new(id, &names).current(own).rows(names.len()).show(ui, at);
    if let Some(i) = list.picked {
        if let Some(factory) = FACTORY.get(i) {
            load(cx, factory);
        } else if st.job.is_none() {
            st.job = Some(if names[i] == SAVE {
                files::save_preset(cx.params.sound())
            } else {
                files::load_preset()
            });
        }
    }
    list.picked.is_none() && !list.close && !ui.input(|i| i.key_pressed(Key::Escape))
}
