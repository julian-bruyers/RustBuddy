use super::Action::*;
use super::*;
use iced::alignment::Horizontal;
use iced::widget::column;

const CARD_PADDING: u16 = 16;
const SECTION_GAP: u32 = 12;
const CONTROL_GAP: u32 = 8;

fn leading() -> Horizontal {
    if rtl() {
        Horizontal::Right
    } else {
        Horizontal::Left
    }
}

fn tag(label: impl Into<String>, selected: bool, a: Action) -> El<'static> {
    button(text(label.into()).size(13))
        .padding([6, 9])
        .style(style(selected))
        .on_press(Msg::Raid(a))
        .into()
}
fn wrapped(mut v: Vec<El<'static>>, spacing: u32) -> El<'static> {
    if rtl() {
        v.reverse();
    }
    Row::with_children(v)
        .spacing(spacing)
        .align_y(Center)
        .wrap()
        .align_x(leading())
        .vertical_spacing(CONTROL_GAP)
        .into()
}
fn line(v: Vec<El<'static>>) -> El<'static> {
    wrapped(v, CONTROL_GAP)
}
fn options_group(title: El<'static>, choices: Vec<El<'static>>) -> El<'static> {
    column![title, line(choices)]
        .align_x(leading())
        .spacing(CONTROL_GAP)
        .into()
}
fn card<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .style(surface(DARK))
        .width(Fill)
        .padding(CARD_PADDING)
        .into()
}
fn caption(label: impl Into<String>) -> El<'static> {
    text(label.into()).size(16).font(bold()).color(FG).into()
}
fn note(label: &'static str) -> El<'static> {
    text(label).size(13).color(DIM).into()
}
fn warn(label: impl Into<String>) -> El<'static> {
    text(label.into()).size(13).color(ACCENT).into()
}
fn range_error(min: u32, max: u32) -> El<'static> {
    warn(format!("{}  {min}–{max}", t().raid_range))
}

impl State {
    fn icon(&self, id: usize, side: u32) -> El<'static> {
        if let Some(Some(handle)) = self.icons.handles.get(id) {
            image(handle.clone()).width(side).height(side).into()
        } else {
            // Keep rows stable while the background loader fills the icon cache.
            space().width(side).height(side).into()
        }
    }
    fn amount(&self, i: usize, n: u64) -> El<'static> {
        controls![
            self.icon(i, 23),
            text(format!("{n} ×")).font(bold()).size(16),
            text(item(i)).size(13).color(DIM)
        ]
        .align_y(Center)
        .spacing(4)
        .into()
    }
    fn weapons(&self, counts: &[u64]) -> El<'static> {
        wrapped(
            enabled(ALL)
                .filter(|&i| counts[i] > 0)
                .map(|i| self.amount(i, counts[i]))
                .collect(),
            16,
        )
    }
    pub fn switch(&self) -> El<'static> {
        controls![
            tag(t().raid_simple, !self.advanced, Mode(false)),
            tag(t().raid_advanced, self.advanced, Mode(true))
        ]
        .spacing(4)
        .into()
    }
    fn search(&self, stock: bool) -> El<'_> {
        let q = self.query.to_lowercase();
        let choose = |i| if stock { AddStock(i) } else { Add(i) };
        let mut rows = column![].spacing(4);
        let mut first = None;
        let mut ids = if stock {
            (0..N)
                .filter(|i| !self.inventory.contains(i))
                .collect::<Vec<_>>()
        } else {
            (0..targets().len()).collect()
        };
        if !stock && !q.is_empty() {
            ids.sort_by_cached_key(|&i| {
                let x = targets()[i];
                let prefix = x.name.to_lowercase().starts_with(&q)
                    || x.title().to_lowercase().starts_with(&q);
                (!prefix, x.grade.is_none())
            });
        }
        for i in ids {
            let (matches, name, id) = if stock {
                let hay = format!("{} {} {}", item(i), english(i), ICONS[i]).to_lowercase();
                (
                    q.split_whitespace().all(|word| hay.contains(word)),
                    item(i).to_owned(),
                    i,
                )
            } else {
                let x = targets()[i];
                (
                    x.search(&q),
                    format!("{}  ·  {} HP", x.title(), x.hp()),
                    N + i,
                )
            };
            if !matches {
                continue;
            }
            first.get_or_insert(i);
            rows = rows.push(
                button(
                    controls![
                        self.icon(id, 30),
                        text(name).size(13).width(Fill),
                        text("+").size(17)
                    ]
                    .align_y(Center)
                    .spacing(CONTROL_GAP),
                )
                .width(Fill)
                .style(style(false))
                .on_press(Msg::Raid(choose(i))),
            );
        }
        let mut query = text_input(t().raid_find, &self.query)
            .id("raid-query")
            .size(14)
            .padding(7)
            .on_input(|s| Msg::Raid(Search(s)));
        if let Some(i) = first {
            query = query.on_submit(Msg::Raid(choose(i)));
        } else {
            rows = rows.push(hint(t().raid_none));
        }
        column![
            query,
            scrollable(rows.padding(iced::Padding {
                right: 10.,
                ..Default::default()
            }))
            .height(183)
        ]
        .spacing(CONTROL_GAP)
        .into()
    }
    fn entry(&self, stock: bool) -> El<'_> {
        let active = self.picker == Some(stock);
        let mut out = column![
            controls![
                caption(if stock {
                    t().raid_stock
                } else {
                    t().raid_targets
                }),
                space().width(Fill),
                tag(
                    if active {
                        "×".to_string()
                    } else {
                        format!("+  {}", t().raid_add)
                    },
                    active,
                    Picker(stock)
                )
            ]
            .align_y(Center)
        ]
        .align_x(leading())
        .spacing(CONTROL_GAP);
        if active {
            out = out.push(self.search(stock));
        }
        if stock {
            for &i in &self.inventory {
                let value = &self.fields[i];
                out = out.push(
                    controls![
                        self.icon(i, 27),
                        text(item(i)).width(Fill).size(14),
                        text_input("?", value)
                            .id(format!("stock-{i}"))
                            .width(92)
                            .padding(5)
                            .size(14)
                            .on_input(move |s| Msg::Raid(Stock(i, s))),
                        tag("×", false, RemoveStock(i))
                    ]
                    .align_y(Center)
                    .spacing(4),
                );
                if !value.is_empty() && self.request.stock[i].is_none() {
                    out = out.push(range_error(0, 999_999_999));
                }
            }
            out = out.push(note(t().raid_unknown));
        } else {
            for (i, g) in self.request.goals.iter().enumerate() {
                let target = targets()[g.id];
                let mut title = column![text(target.title()).size(14)]
                    .width(Fill)
                    .align_x(leading())
                    .spacing(2);
                if self.advanced || g.hp != target.hp() || self.hp[i] != g.hp.to_string() {
                    if self.editing == Some(i) || number(&self.hp[i], 1, target.hp()).is_none() {
                        title = title.push(
                            controls![
                                text_input("HP", &self.hp[i])
                                    .id("raid-hp")
                                    .size(13)
                                    .padding(4)
                                    .width(57)
                                    .on_input(move |s| Msg::Raid(Hp(i, s)))
                                    .on_submit(Msg::Raid(EditHp(i))),
                                text(format!("/ {} HP", target.hp())).size(12).color(DIM)
                            ]
                            .spacing(4)
                            .align_y(Center),
                        );
                    } else {
                        title = title.push(
                            button(text(format!("{} HP", g.hp)).size(12).color(SELECTED_TEXT))
                                .padding([2, 4])
                                .style(style(false))
                                .on_press(Msg::Raid(EditHp(i))),
                        );
                    }
                }
                out = out.push(
                    controls![
                        self.icon(N + g.id, 31),
                        title,
                        tag(
                            "−",
                            false,
                            if g.qty == 1 {
                                Remove(i)
                            } else {
                                Quantity(i, (g.qty - 1).to_string())
                            }
                        ),
                        text_input("1", &self.qty[i])
                            .width(39)
                            .padding(5)
                            .size(14)
                            .on_input(move |s| Msg::Raid(Quantity(i, s))),
                        tag("+", false, Quantity(i, (g.qty + 1).min(999).to_string())),
                        tag("×", false, Remove(i))
                    ]
                    .spacing(4)
                    .align_y(Center),
                );
                if number(&self.qty[i], 1, 999).is_none() {
                    out = out.push(range_error(1, 999));
                }
                if number(&self.hp[i], 1, target.hp()).is_none() {
                    out = out.push(range_error(1, target.hp()));
                }
            }
            if self.request.goals.is_empty() && !active {
                for id in [0, 1, 23] {
                    out = out.push(
                        button(
                            controls![
                                self.icon(N + id, 26),
                                text(targets()[id].title()).width(Fill).size(14),
                                text("+")
                            ]
                            .spacing(CONTROL_GAP)
                            .align_y(Center),
                        )
                        .style(style(false))
                        .width(Fill)
                        .padding([4, 8])
                        .on_press(Msg::Raid(Add(id))),
                    );
                }
            }
            if self.advanced && !self.request.goals.is_empty() {
                out = out.push(note(t().raid_split));
            }
        }
        out.into()
    }
    fn options(&self) -> El<'static> {
        let r = &self.request;
        let recipe = if r.mixing {
            t().raid_mixer
        } else {
            t().raid_bench
        };
        if !self.advanced {
            let mut active = vec![];
            if r.allowed != STANDARD {
                active.extend(enabled(r.allowed).map(item));
            }
            if r.mixing {
                active.push(recipe);
            }
            if r.catapult && r.allowed & (1 << PROPANE) != 0 {
                active.push(t().raid_catapult);
            }
            if self.filter != 0 {
                active.push(t().raid_filter);
            }
            if active.is_empty() {
                return space().height(0).into();
            }
            return text(format!("{}  ·  {}", t().raid_advanced, active.join(" · ")))
                .color(SELECTED_TEXT)
                .size(13)
                .into();
        }
        let mut chips = vec![
            tag(t().raid_standard, r.allowed == STANDARD, Weapons(STANDARD)),
            tag(t().raid_all, r.allowed == ALL, Weapons(ALL)),
        ];
        for i in enabled(ALL) {
            let bit = 1 << i;
            chips.push(
                mouse_area(
                    button(
                        controls![self.icon(i, 21), text(item(i)).size(13)]
                            .height(21)
                            .align_y(Center)
                            .spacing(4),
                    )
                    .style(style(r.allowed & bit != 0))
                    .padding([4, 8])
                    .on_press(Msg::Raid(Weapons(r.allowed ^ bit))),
                )
                .on_right_press(Msg::Raid(Weapons(bit)))
                .into(),
            );
        }
        let heading = controls![
            caption(t().raid_weapons),
            container(note(t().raid_only))
                .width(Fill)
                .align_x(if rtl() {
                    Horizontal::Left
                } else {
                    Horizontal::Right
                })
        ]
        .spacing(SECTION_GAP)
        .align_y(Center);
        let mut recipes = vec![options_group(
            caption(item(POWDER)),
            vec![
                tag(t().raid_bench, !r.mixing, Mixing(false)),
                tag(t().raid_mixer, r.mixing, Mixing(true)),
            ],
        )];
        if r.allowed & (1 << PROPANE) != 0 {
            recipes.push(options_group(
                caption(item(PROPANE)),
                vec![
                    tag(t().raid_hand, !r.catapult, Catapult(false)),
                    tag(t().raid_catapult, r.catapult, Catapult(true)),
                ],
            ));
        }
        card(
            column![options_group(heading.into(), chips), wrapped(recipes, 24)]
                .align_x(leading())
                .spacing(16),
        )
    }
    fn filters(&self) -> El<'static> {
        let mut chips = vec![
            tag(t().raid_all, self.filter == 0, Filter(0)),
            tag(
                format!("{} + {}", item(SULFUR), item(COAL)),
                self.filter == (3 << SULFUR),
                Filter(3 << SULFUR),
            ),
        ];
        for i in (SULFUR..N).chain(EXP..SULFUR) {
            chips.push(tag(
                item(i),
                self.filter & (1 << i) != 0,
                Filter(self.filter ^ (1 << i)),
            ));
        }
        card(options_group(caption(t().raid_filter), chips))
    }

    fn variant(&self, v: &Variant, first: bool) -> El<'static> {
        let b = &v.bill;
        let stock = self.request.stock.iter().any(Option::is_some);
        let id = v.weapon.unwrap_or(W);
        let expanded = self.details == Some(id);
        let name = v.weapon.map_or(t().raid_mixed, item);
        let (state, color) = match b.status {
            _ if !stock => (t().raid_total, DIM),
            Status::Ready => (t().raid_ready, GREEN),
            Status::Check => (t().raid_check, SELECTED_TEXT),
            Status::Short => (t().raid_short, ACCENT),
        };
        let mut out = column![
            controls![
                text(if first {
                    format!("{}  ·  {name}", t().raid_plan)
                } else {
                    name.to_string()
                })
                .size(17)
                .font(bold())
                .color(if first { GREEN } else { FG }),
                space().width(Fill),
                text(state).size(14).color(color),
                tag(
                    if expanded { "−" } else { t().raid_details },
                    expanded,
                    Details(id)
                )
            ]
            .spacing(CONTROL_GAP)
            .align_y(Center)
        ]
        .align_x(leading())
        .spacing(SECTION_GAP);
        let counts =
            std::array::from_fn::<_, W, _>(|i| v.allocation.iter().map(|x| x[i]).sum::<u64>());
        out = out.push(self.weapons(&counts));
        let show = |i: usize| !self.advanced || self.filter == 0 || self.filter & (1 << i) != 0;
        let mut costs = vec![];
        if stock {
            for (i, &n) in counts.iter().enumerate() {
                if n > b.used[i] {
                    costs.push(self.amount(i, n - b.used[i]));
                }
            }
        }
        for i in (SULFUR..N).chain(EXP..SULFUR) {
            if show(i)
                && ((SULFUR..=COAL).contains(&i)
                    || (self.advanced && b.need[i] > 0 && (i >= SULFUR || self.filter != 0)))
            {
                costs.push(self.amount(i, b.need[i]));
            }
        }
        if !costs.is_empty() {
            costs.insert(0, caption(t().raid_make));
            out = out.push(wrapped(costs, 16));
        }
        if stock {
            for i in [PIPE, TANK] {
                if b.missing[i] > 0 {
                    let label = if self.request.stock[i].is_some() {
                        t().raid_short
                    } else {
                        t().raid_check
                    };
                    out = out.push(line(vec![
                        warn(label),
                        self.amount(i, b.missing[i]),
                        hint(t().raid_component),
                    ]));
                }
            }
            for known in [true, false] {
                let mut missing = vec![];
                for i in SULFUR..N {
                    if b.missing[i] > 0 && self.request.stock[i].is_some() == known {
                        missing.push(self.amount(i, b.missing[i]));
                    }
                }
                if !missing.is_empty() {
                    missing.insert(
                        0,
                        warn(if known {
                            t().raid_short
                        } else {
                            t().raid_check
                        }),
                    );
                    out = out.push(wrapped(missing, 16));
                }
            }
        }
        if v.estimated {
            out = out.push(warn(t().raid_estimate));
        }
        if expanded {
            if v.weapon.is_none() {
                for (g, x) in self.request.goals.iter().zip(&v.allocation) {
                    out = out.push(
                        controls![
                            text(format!(
                                "{} × {} · {} HP",
                                g.qty,
                                targets()[g.id].title(),
                                g.hp
                            ))
                            .size(13)
                            .width(FillPortion(2)),
                            container(self.weapons(x)).width(FillPortion(3))
                        ]
                        .align_y(Center)
                        .spacing(SECTION_GAP),
                    );
                }
            }
            out = out.push(
                controls![
                    text(t().raid_details).size(14).width(FillPortion(2)),
                    text(t().raid_total).size(13).width(Fill),
                    text(t().raid_used).size(13).width(Fill),
                    text(t().raid_make).size(13).width(Fill),
                    text(t().raid_surplus).size(13).width(Fill)
                ]
                .spacing(CONTROL_GAP),
            );
            for i in 0..N {
                if b.need[i] == 0 || (i >= W && !show(i)) {
                    continue;
                }
                out = out.push(
                    controls![
                        controls![self.icon(i, 21), text(item(i)).size(13)]
                            .spacing(CONTROL_GAP)
                            .align_y(Center)
                            .width(FillPortion(2)),
                        text(b.need[i]).size(13).width(Fill),
                        text(b.used[i]).size(13).width(Fill),
                        text(if i < SULFUR {
                            b.made[i].to_string()
                        } else {
                            "–".into()
                        })
                        .size(13)
                        .width(Fill),
                        text((b.made[i] + b.used[i]).saturating_sub(b.need[i]))
                            .size(13)
                            .width(Fill)
                    ]
                    .spacing(CONTROL_GAP)
                    .align_y(Center),
                );
            }
            out = out.push(note(t().raid_note));
        }
        card(out)
    }
    fn capacity(&self, r: &Report) -> El<'static> {
        let mut out = column![caption(t().raid_capacity)]
            .align_x(leading())
            .spacing(CONTROL_GAP);
        if r.capacity.values().any(|c| c.limited) {
            out = out.push(warn(format!("≈  {}", t().raid_limited)));
        }
        if self.request.allowed.count_ones() > 1 || self.request.allowed & (1 << FIRE) != 0 {
            out = out.push(note(t().raid_note));
        }
        out = out.push(
            controls![
                space().width(FillPortion(2)),
                text(t().raid_now).size(13).width(Fill),
                text(t().raid_crafted).size(13).width(Fill),
                text(t().raid_possible).size(13).width(Fill)
            ]
            .spacing(CONTROL_GAP),
        );
        let mut ids: Vec<_> = (0..targets().len()).collect();
        ids.sort_by_key(|&i| {
            (
                r.capacity[&targets()[i].profile].possible == 0,
                !matches!(i,0..=3|23..=25),
            )
        });
        for i in ids {
            let target = targets()[i];
            let c = r.capacity[&target.profile];
            let supported =
                enabled(self.request.allowed).any(|w| target.damage(self.request.catapult)[w] != 0);
            let value = |n: u64| {
                let s = if !supported {
                    "–".into()
                } else if c.limited && n > 0 {
                    format!("≈ {n}")
                } else {
                    n.to_string()
                };
                text(s)
                    .size(14)
                    .width(Fill)
                    .color(if n == 0 { DIM } else { GREEN })
            };
            let conditional = c.possible > c.crafted;
            let name = controls![self.icon(N + i, 29), text(target.title()).size(13)]
                .align_y(Center)
                .spacing(CONTROL_GAP)
                .width(FillPortion(2));
            let select = button(
                controls![name, value(c.now), value(c.crafted)]
                    .spacing(CONTROL_GAP)
                    .align_y(Center),
            )
            .style(style(false))
            .padding([4, 8])
            .width(FillPortion(4))
            .on_press(Msg::Raid(Add(i)));
            let check = button(
                controls![
                    value(c.possible),
                    text(if c.possible > 0 { "⌄" } else { "+" }).size(14)
                ]
                .align_y(Center),
            )
            .style(style(self.check == Some(i)))
            .padding([10, 8])
            .width(Fill)
            .on_press(Msg::Raid(if c.possible > 0 { Check(i) } else { Add(i) }));
            out = out.push(controls![select, check].spacing(4));
            if self.check == Some(i) {
                out = out.push(self.weapons(&c.loadout));
                if !conditional {
                    continue;
                }
                let mut missing = vec![warn(t().raid_check)];
                for j in SULFUR..N {
                    if c.checks[j] > 0 {
                        missing.push(self.amount(j, c.checks[j]));
                    }
                }
                if missing.len() == 1 {
                    missing = vec![warn(t().raid_estimate)];
                }
                out = out.push(wrapped(missing, 16));
            }
        }
        card(out)
    }
    pub fn view(&self) -> El<'_> {
        let inputs = responsive(|size| -> El<'_> {
            if size.width < 605. {
                column![card(self.entry(false)), card(self.entry(true))]
                    .spacing(SECTION_GAP)
                    .into()
            } else {
                // A shared background lets the taller list set both card heights.
                let gap = container(space())
                    .width(SECTION_GAP)
                    .height(Fill)
                    .style(|theme: &Theme| theme.palette().background.into());
                container(
                    controls![
                        container(self.entry(false))
                            .width(FillPortion(11))
                            .padding(CARD_PADDING),
                        gap,
                        container(self.entry(true))
                            .width(FillPortion(10))
                            .padding(CARD_PADDING),
                        space().height(176)
                    ]
                    .height(iced::Length::Shrink),
                )
                .style(surface(DARK))
                .into()
            }
        });
        let mut main = column![inputs].align_x(leading()).spacing(SECTION_GAP);
        if self.advanced {
            main = main.push(self.options());
        }
        let mut actions = vec![tag(t().raid_reset, false, Reset)];
        if self.icons.missing > 0 {
            actions.push(warn(format!("{}  {}", t().raid_absent, self.icons.missing)));
        }
        if self.advanced || self.icons.missing > 0 {
            actions.push(tag(t().raid_icons, false, ChooseFolder));
        }
        if !self.advanced {
            actions.push(self.options());
        }
        main = main.push(line(actions));
        if let Some(r) = &self.report {
            if !r.capacity.is_empty() {
                main = main.push(self.capacity(r));
            } else if self.request.goals.is_empty() {
                main = main.push(hint(t().raid_empty));
            } else {
                if r.limited {
                    main = main.push(warn(t().raid_limited));
                }
                if r.unsupported != 0 {
                    main = main.push(warn(format!(
                        "{}  ·  {}",
                        t().raid_unsupported,
                        enabled(r.unsupported)
                            .map(item)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
                if let Some(best) = r.plans.first() {
                    main = main.push(self.variant(best, true));
                    if self.advanced {
                        main = main.push(self.filters());
                        if r.plans.len() > 1 {
                            main = main.push(caption(t().raid_compare));
                        }
                        for v in r.plans.iter().skip(1) {
                            main = main.push(self.variant(v, false));
                        }
                    }
                }
            }
        } else if self.pending {
            main = main.push(hint(t().raid_working));
        } else if self.valid() {
            main = main.push(warn(t().error));
        }
        main.into()
    }
}
