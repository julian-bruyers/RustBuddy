use super::*;
use crate::raid::{Goal, Report, Request, Variant, catalog::*, crafting::Status, enabled};
use iced::Task;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
mod icons;
#[cfg(test)]
mod tests;
mod view;

#[derive(Debug, Clone)]
pub enum Action {
    Focus(bool),
    Escape,
    Check(usize),
    Mode(bool),
    Reset,
    Picker(bool),
    Search(String),
    Add(usize),
    AddStock(usize),
    Stock(usize, String),
    RemoveStock(usize),
    Quantity(usize, String),
    Remove(usize),
    EditHp(usize),
    Hp(usize, String),
    Weapons(u16),
    Mixing(bool),
    Catapult(bool),
    Filter(u32),
    Details(usize),
    ChooseFolder,
    InitialImages(Arc<icons::Icons>),
    Images(Arc<icons::Icons>),
    Calculated(Arc<AtomicBool>, Option<Arc<Report>>),
}

#[derive(Default)]
pub struct State {
    request: Request,
    advanced: bool,
    inventory: Vec<usize>,
    fields: [String; N],
    qty: Vec<String>,
    hp: Vec<String>,
    editing: Option<usize>,
    picker: Option<bool>, // true for inventory
    query: String,
    filter: u32,
    details: Option<usize>,
    check: Option<usize>,
    icons: Arc<icons::Icons>,
    loading: bool,
    report: Option<Arc<Report>>,
    pending: bool,
    cancel: Arc<AtomicBool>,
}
fn number(s: &str, low: u32, high: u32) -> Option<u32> {
    if s.is_empty() || s.len() > 9 || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|n| (low..=high).contains(n))
}

impl State {
    pub fn new(mixing: bool) -> Self {
        Self {
            inventory: vec![SULFUR, COAL],
            request: Request {
                mixing,
                ..Default::default()
            },
            report: Some(Arc::default()),
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub(crate) fn hide_test_icons(&mut self) -> Action {
        Action::Images(std::mem::take(&mut self.icons))
    }
    #[cfg(test)]
    pub(crate) fn preview(&mut self, case: &str) {
        let icons = if self.icons.handles.is_empty() {
            Arc::new(icons::load(None, |_| {}))
        } else {
            self.icons.clone()
        };
        *self = Self {
            icons,
            ..Self::new(false)
        };
        if case == "search" {
            self.picker = Some(false);
            self.query = "wall".into();
            return;
        }
        if case == "empty" {
            return;
        }
        self.advanced = matches!(case, "compare" | "full");
        if case == "full" {
            self.add_row(Goal::full(23));
            self.add_row(Goal::full(1));
            self.request.allowed = ALL;
        } else if case == "inventory" {
            self.fields[SULFUR] = "5600".into();
            self.request.stock[SULFUR] = Some(5600);
            self.check = Some(0);
        } else if case == "compare" {
            self.add_row(Goal::full(1));
            self.request.allowed = 3;
            self.filter = 3 << SULFUR;
        } else {
            self.add_row(Goal::full(23));
            self.add_row(Goal::full(1));
            self.inventory.push(ROCKET);
            self.fields[ROCKET] = "2".into();
            self.request.stock[ROCKET] = Some(2);
            self.request.allowed = 1;
        }
        self.report = Some(Arc::new(self.request.solve(&self.cancel)));
    }
    pub fn mixing(&self) -> bool {
        self.request.mixing
    }
    pub fn open(&mut self) -> Task<Msg> {
        if self.loading || !self.icons.handles.is_empty() {
            return Task::none();
        }
        self.load(None)
    }
    fn load(&mut self, folder: Option<std::path::PathBuf>) -> Task<Msg> {
        self.loading = true;
        let (send, first) = iced::futures::channel::oneshot::channel();
        let preview = Task::perform(first, |result| match result {
            Ok(icons) => Msg::Raid(Action::InitialImages(icons)),
            Err(_) => Msg::Noop,
        });
        let complete = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    icons::load(folder, |initial| {
                        let _ = send.send(Arc::new(initial));
                    })
                })
                .await
                .unwrap_or_default()
            },
            |icons| Msg::Raid(Action::Images(Arc::new(icons))),
        );
        Task::batch([preview, complete])
    }
    fn add_row(&mut self, g: Goal) {
        self.qty.push(g.qty.to_string());
        self.hp.push(g.hp.to_string());
        self.request.goals.push(g);
    }
    fn valid(&self) -> bool {
        self.request.goals.iter().enumerate().all(|(i, g)| {
            number(&self.qty[i], 1, 999).is_some()
                && number(&self.hp[i], 1, targets()[g.id].hp()).is_some()
        }) && self
            .fields
            .iter()
            .all(|s| s.is_empty() || number(s, 0, 999_999_999).is_some())
    }
    pub fn update(&mut self, action: Action) -> Task<Msg> {
        use self::Action::*;
        let none = Task::none();
        let focus_hp = matches!(action, EditHp(_));
        match action {
            Focus(prev) => {
                return if prev {
                    operation::focus_previous()
                } else {
                    operation::focus_next()
                };
            }
            Escape => {
                self.picker = None;
                self.query.clear();
                return none;
            }
            Check(i) => {
                self.check = (self.check != Some(i)).then_some(i);
                return none;
            }
            Mode(a) => {
                self.advanced = a;
                return none;
            }
            Picker(stock) => {
                self.picker = if self.picker == Some(stock) {
                    None
                } else {
                    Some(stock)
                };
                self.query.clear();
                return if self.picker.is_some() {
                    operation::focus("raid-query")
                } else {
                    none
                };
            }
            Search(q) => {
                self.query = q;
                return none;
            }
            Filter(f) => {
                self.filter = f;
                return none;
            }
            Details(i) => {
                self.details = (self.details != Some(i)).then_some(i);
                return none;
            }
            InitialImages(images) => {
                if self.loading && self.icons.handles.is_empty() {
                    self.icons = images;
                }
                return none;
            }
            Images(images) => {
                self.icons = images;
                self.loading = false;
                return none;
            }
            ChooseFolder => {
                if !self.loading
                    && let Some(path) = rfd::FileDialog::new()
                        .set_title(t().raid_icons)
                        .pick_folder()
                {
                    return self.load(Some(path));
                }
                return none;
            }
            Calculated(token, report) => {
                if Arc::ptr_eq(&self.cancel, &token) && !token.load(Ordering::Relaxed) {
                    self.pending = false;
                    self.report = report;
                }
                return none;
            }
            Reset => {
                self.cancel.store(true, Ordering::Relaxed);
                *self = Self {
                    icons: self.icons.clone(),
                    loading: self.loading,
                    advanced: self.advanced,
                    ..Self::new(self.mixing())
                };
                return none;
            }
            AddStock(id) => {
                self.picker = None;
                self.query.clear();
                if !self.inventory.contains(&id) {
                    self.inventory.push(id);
                }
                return operation::focus(format!("stock-{id}"));
            }
            Add(id) => {
                self.picker = None;
                self.query.clear();
                let goal = Goal::full(id);
                if let Some(i) = self
                    .request
                    .goals
                    .iter()
                    .position(|g| g.id == id && g.hp == goal.hp && g.qty < 999)
                {
                    return self.update(Quantity(i, (self.request.goals[i].qty + 1).to_string()));
                }
                self.add_row(goal);
            }
            Remove(i) => {
                self.request.goals.remove(i);
                self.qty.remove(i);
                self.hp.remove(i);
                self.editing = None;
            }
            Quantity(i, s) => {
                if let Some(q) = number(&s, 1, 999) {
                    self.request.goals[i].qty = q;
                }
                self.qty[i] = s;
            }
            EditHp(i) => {
                let mut g = self.request.goals[i];
                if g.qty > 1 {
                    self.request.goals[i].qty -= 1;
                    self.qty[i] = (g.qty - 1).to_string();
                    g.qty = 1;
                    self.editing = Some(self.qty.len());
                    self.add_row(g);
                } else {
                    self.editing = (self.editing != Some(i)).then_some(i);
                    return if self.editing.is_some() {
                        operation::focus("raid-hp")
                    } else {
                        none
                    };
                }
            }
            Hp(i, s) => {
                let g = &mut self.request.goals[i];
                if let Some(h) = number(&s, 1, targets()[g.id].hp()) {
                    g.hp = h;
                }
                self.hp[i] = s;
            }
            RemoveStock(i) => {
                self.inventory.retain(|&j| j != i);
                self.fields[i].clear();
                self.request.stock[i] = None;
            }
            Stock(i, s) => {
                self.request.stock[i] = number(&s, 0, 999_999_999).map(u64::from);
                self.fields[i] = s;
            }
            Weapons(mask) => {
                if mask == 0 {
                    return none;
                }
                self.request.allowed = mask;
            }
            Mixing(m) => self.request.mixing = m,
            Catapult(c) => self.request.catapult = c,
        }
        self.cancel.store(true, Ordering::Relaxed);
        self.report = None;
        self.check = None;
        self.pending = self.valid();
        if !self.pending {
            return none;
        }
        self.cancel = Arc::default();
        let token = self.cancel.clone();
        let req = self.request.clone();
        let task = Task::perform(
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(75)).await;
                if token.load(Ordering::Relaxed) {
                    return Msg::Noop;
                }
                let job = token.clone();
                let report = tokio::task::spawn_blocking(move || Arc::new(req.solve(&job)))
                    .await
                    .ok();
                Msg::Raid(Calculated(token, report))
            },
            std::convert::identity,
        );
        if focus_hp {
            Task::batch([task, operation::focus("raid-hp")])
        } else {
            task
        }
    }
}
