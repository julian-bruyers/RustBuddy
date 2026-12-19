use super::*;
use crate::{art, config::Sight};

fn image(data: &[[u8; 4]], width: i32) -> Pixels<'_> {
    Pixels {
        bgra: data,
        width,
        height: data.len() as i32 / width,
    }
}

#[test]
#[ignore = "manual release benchmark, no desktop access"]
fn classifier_cost() {
    use std::hint::black_box;
    let mask = art::render(&Sight::default()).unwrap().0;
    for scale in [1.0, 2.0] {
        let w = (800.0 * scale) as i32;
        let h = (168.0 * scale) as i32;
        let mut belt = vec![[20; 4]; (w * h) as usize];
        for i in 0..6 {
            let x = w / 2 + ((96 * i - 299) as f32 * scale) as i32;
            for y in h - (117.0 * scale) as i32..h - (27.0 * scale) as i32 {
                let offset = (y * w + x) as usize;
                belt[offset..offset + (90.0 * scale) as usize].fill([55; 4]);
            }
        }
        let belt = image(&belt, w);
        let blank = vec![[45; 4]; (112.0 * 440.0 * scale * scale) as usize];
        let map = image(&blank, (112.0 * scale) as i32);
        let side = dot_side(scale);
        let center_pixels = vec![[45; 4]; (side * side) as usize];
        let center = image(&center_pixels, side);
        assert!(belt.hotbar(scale));
        let bench = |label: &str, check: &dyn Fn() -> bool| {
            let start = Instant::now();
            for _ in 0..5000 {
                black_box(check());
            }
            println!("{scale}x {label}: {:?}", start.elapsed() / 5000);
        };
        bench("belt", &|| black_box(&belt).hotbar(scale));
        bench("map", &|| black_box(&map).map(scale));
        bench("center", &|| black_box(&center).dot(scale, Some(&mask)));
    }
}

#[test]
fn read_budget_and_visibility() {
    let mut scans = Scans::default();
    let mut now = Instant::now();
    let elapsed = Duration::from_millis(10);
    for (i, expected) in [Probe::Belt, Probe::Dot, Probe::Map]
        .into_iter()
        .enumerate()
    {
        let probe = scans.next(0, now);
        assert_eq!(probe, expected);
        let (show, delay) = scans.finish(probe, true, elapsed);
        assert_eq!(show, i == 2);
        now += delay;
    }
    let start = now;
    let mut reads = 0;
    while now - start < Duration::from_secs(10) {
        let probe = scans.next(0, now);
        let (show, delay) = scans.finish(probe, true, elapsed);
        assert!(show);
        now += delay;
        reads += 1;
    }
    assert_eq!(reads, 100);
    assert_eq!(scans.next(1, now), Probe::Belt);
    assert!(!scans.finish(Probe::Belt, true, elapsed).0);
    assert_eq!(scans.next(1, now + MAX_AGE), Probe::Belt);
}

#[test]
fn require_new_evidence_after_interaction_and_map() {
    let mut scans = Scans::default();
    let mut now = Instant::now();
    let mut step = |expected, allowed| {
        let probe = scans.next(0, now);
        assert_eq!(probe, expected);
        let (show, interval) = scans.finish(probe, allowed, Duration::from_millis(1));
        now += interval;
        show
    };
    assert!(!step(Probe::Belt, false));
    assert!(!step(Probe::Belt, true));
    assert!(!step(Probe::Dot, false));
    assert!(!step(Probe::Map, true));
    assert!(step(Probe::Dot, true));
    assert!(!step(Probe::Map, false));
    assert!(!step(Probe::Map, false));
    assert!(!step(Probe::Map, true));
    assert!(!step(Probe::Belt, true));
    assert!(!step(Probe::Dot, true));
    assert!(step(Probe::Map, true));
}

#[test]
fn discard_results_after_focus_loss_or_timeout() {
    let view = Viewport {
        hwnd: 1,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let (tx, _requests) = mpsc::sync_channel(1);
    let (results, rx) = mpsc::channel();
    let mut detector = Detector {
        worker: Some(Worker { tx, rx }),
        view: Some(view),
        pending: true,
        ..Default::default()
    };
    let frame = |generation, sent| ResultFrame {
        generation,
        sent,
        show: true,
        interval: Duration::from_millis(80),
    };
    assert!(!detector.visible(None, None));
    results.send(frame(0, Instant::now())).unwrap();
    assert!(!detector.visible(Some(view), None));
    results.send(frame(2, Instant::now() - MAX_AGE)).unwrap();
    assert!(!detector.visible(Some(view), None));
    detector.pending = true;
    results.send(frame(2, Instant::now())).unwrap();
    assert!(detector.visible(Some(view), None));
    assert!(!detector.visible(None, None));
}

#[test]
fn centered_lock_only() {
    let clip = RECT {
        left: 960,
        right: 960,
        top: 540,
        bottom: 540,
    };
    assert!(center_lock((960, 540), clip));
    assert!(!center_lock((960, 527), clip));
    assert!(!center_lock(
        (960, 540),
        RECT {
            left: 0,
            right: 1920,
            top: 0,
            bottom: 1080
        }
    ));
}

#[test]
fn dot_needs_fill_and_round_edges() {
    let mut px = vec![[35; 4]; 64 * 64];
    for scale in [0.8, 1., 1.5, 2., 4.] {
        let radius = 5. * scale;
        for shape in ["disk", "square", "ring", "cross", "sky", "off-center"] {
            for (i, p) in px.iter_mut().enumerate() {
                let x = (i % 64) as f32 - 31.5;
                let y = (i / 64) as f32 - 31.5;
                let d = x.hypot(y);
                let bright = match shape {
                    "disk" => d < radius,
                    "square" => x.abs().max(y.abs()) < radius,
                    "ring" => (d - radius).abs() < 1.2,
                    "cross" => x.abs().min(y.abs()) < 2.,
                    "off-center" => (x - 5.).hypot(y) < radius,
                    _ => true,
                };
                *p = if bright {
                    [210, 220, 231, 255]
                } else {
                    [24; 4]
                };
            }
            assert_eq!(
                image(&px, 64).dot(scale, None),
                shape == "disk",
                "{shape} {scale}"
            );
        }
    }
}

fn composite(mut bg: Vec<[u8; 4]>, pm: &Pixmap) -> Vec<[u8; 4]> {
    for (i, p) in pm.pixels().iter().enumerate() {
        let x = i % pm.width() as usize + 32 - pm.width() as usize / 2;
        let y = i / pm.width() as usize + 32 - pm.height() as usize / 2;
        let dst = &mut bg[y * 64 + x];
        for (c, v) in [p.blue(), p.green(), p.red()].into_iter().enumerate() {
            dst[c] = v + ((dst[c] as u16 * (255 - p.alpha() as u16)) / 255) as u8;
        }
    }
    bg
}

#[test]
fn ignore_own_white_sight() {
    let dot = art::render(&Sight {
        shape: 0,
        size: 56,
        outline: 0,
        color: "FFFFFF".into(),
        ..Default::default()
    })
    .unwrap()
    .0;
    let px = composite(vec![[20; 4]; 64 * 64], &dot);
    assert!(image(&px, 64).dot(1., None));
    assert!(!image(&px, 64).dot(1., Some(&dot)));
}

#[test]
fn require_both_map_landmarks() {
    let mut strip = vec![[13; 4]; 120 * 440];
    assert!(!image(&strip, 120).map(1.));
    for (i, p) in strip.iter_mut().enumerate() {
        let d = (i as f32 % 120. - 64.).hypot((i / 120) as f32 - 314.);
        if d < 33. {
            *p = if d < 5. { [140; 4] } else { [77; 4] };
        }
    }
    assert!(image(&strip, 120).map(1.));
    strip[..250 * 120].fill([120; 4]);
    assert!(!image(&strip, 120).map(1.));
}

#[test]
fn belt_needs_slots_and_gaps() {
    for scale in [0.75, 1., 1.5, 2.] {
        let px = |n: f32| (n * scale).round() as i32;
        let w = px(800.);
        let h = px(168.);
        let mut data = vec![[16; 4]; (w * h) as usize];
        for i in 0..6 {
            for y in h - px(117.)..h - px(27.) {
                let x = w / 2 - px(299.) + i * px(96.);
                data[(y * w + x) as usize..(y * w + x + px(90.)) as usize].fill([58; 4]);
            }
        }
        assert!(image(&data, w).hotbar(scale), "scale {scale}");
        data[((h - px(117.)) * w) as usize..((h - px(27.)) * w) as usize].fill([58; 4]);
        assert!(!image(&data, w).hotbar(scale));
    }
}

// Exercise the same physical subregions as the native capture path without
// redistributing player screenshots or needing Rust running in CI.
#[test]
#[ignore = "set RB_DOOR_PNG and RB_MAP_PNG to the 1920x1080 reference images"]
fn reference_scenes() {
    for (file, is_map) in [("RB_DOOR_PNG", false), ("RB_MAP_PNG", true)] {
        let scene = Pixmap::load_png(std::env::var(file).unwrap()).unwrap();
        assert_eq!((scene.width(), scene.height()), (1920, 1080));
        let crop = |x: usize, y: usize, w: usize, h: usize| {
            let mut px = Vec::new();
            for row in y..y + h {
                for p in &scene.pixels()[row * 1920 + x..row * 1920 + x + w] {
                    px.push([p.blue(), p.green(), p.red(), 255]);
                }
            }
            px
        };
        let belt = crop(560, 912, 800, 168);
        let edge = crop(1808, 540, 112, 440);
        let dot = crop(928, 508, 64, 64);
        let center = crop(951, 531, 18, 18);
        assert_eq!(dot_side(1.), 18);
        assert_eq!(image(&center, 18).dot(1., None), !is_map);
        assert!(image(&belt, 800).hotbar(1.), "belt {file}");
        assert_eq!(image(&edge, 112).map(1.), is_map, "map {file}");
        assert_eq!(image(&dot, 64).dot(1., None), !is_map, "dot {file}");
        for sight in [
            Sight::default(),
            Sight {
                shape: 1,
                size: 20,
                color: "FBF8EE".into(),
                ..Default::default()
            },
        ] {
            let mask = art::render(&sight).unwrap().0;
            let with_cross = composite(dot.clone(), &mask);
            let center: Vec<_> = with_cross
                .as_chunks::<64>()
                .0
                .iter()
                .skip(23)
                .take(18)
                .flat_map(|row| row[23..41].iter().copied())
                .collect();
            assert_eq!(image(&center, 18).dot(1., Some(&mask)), !is_map);
            assert_eq!(
                image(&with_cross, 64).dot(1., Some(&mask)),
                !is_map,
                "{} {file}",
                sight.shape
            );
        }
    }
}
