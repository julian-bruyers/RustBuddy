use super::*;

fn output(p: &Profile, channel: usize) -> [u16; 256] {
    let source: [u16; 256] = std::array::from_fn(|i| i as u16 * 257);
    let mut dst = [0; 256];
    p.ramp(channel, &source, &mut dst);
    assert_eq!((dst[0], dst[255]), (0, u16::MAX));
    assert!(dst.is_sorted());
    dst
}

#[test]
fn factory_profiles_preserve_order_and_protect_highlights() {
    for index in 0..BUILTINS {
        let p = factory(index);
        assert!(p.valid());
        for channel in 1..=3 {
            let y = output(&p, channel);
            assert!(y[8] > 8 * 257);
            if index == 1 || index == 2 {
                for (i, &v) in y.iter().enumerate().skip(192) {
                    assert_eq!(v, i as u16 * 257);
                }
            }
        }
    }
    let spread = |i| {
        let y = output(&factory(i), 1);
        y[6] - y[4]
    };
    assert!(spread(2) > spread(1) && spread(1) > spread(0));
}

#[test]
fn focus_enhances_lower_shadows_and_rgb_controls_are_independent() {
    let mut p = factory(1);
    p.tuning.focus = 0;
    let wide = output(&p, 1);
    p.tuning.focus = 100;
    let narrow = output(&p, 1);
    assert_eq!(narrow[4], wide[4]);
    assert!(narrow[8] > wide[8]);
    assert_eq!(narrow[192], wide[192]);
    p.tuning.rgb[1] = 45;
    assert_eq!(output(&p, 1), narrow);
    assert!(output(&p, 2)[8] > narrow[8]);
    assert!(output(&p, 3)[8] < narrow[8]);
}

#[test]
fn editing_is_bounded_and_channels_reset_independently() {
    let mut p = factory(0);
    p.set_point(0, 0, 45);
    p.set_point(1, LAST, 120);
    assert_eq!(p, factory(0));
    let before = p.knots(0);
    p.set_point(0, 4, 255);
    assert_eq!(p.knots(0)[4], before[5]);
    p.set_point(2, 4, 0);
    assert_eq!(p.knots(2)[4], before[3]);
    assert!(output(&p, 1)[8] > output(&p, 2)[8]);
    p.clear(2);
    assert_eq!(output(&p, 1), output(&p, 2));
    p.clear(0);
    assert_eq!(p, factory(0));
    p.gamma = 250;
    p.tuning = Tuning {
        black: 32,
        contrast: 100,
        shadows: 100,
        focus: 100,
        rgb: [100, -100, 0],
        protection: 100,
        ..Tuning::default()
    };
    for channel in 1..=3 {
        output(&p, channel);
        p.set_point(channel, 3, 200);
        output(&p, channel);
    }
}

#[test]
fn legacy_config_keeps_gamma_and_saves_independent_profiles() -> Result<()> {
    let mut c: Config = toml::from_str("gamma = 165")?;
    c.validate()?;
    for (i, &v) in output(&c.profile(), 1).iter().enumerate() {
        assert_eq!(
            v,
            ((i as f64 / 255.).powf(100. / 165.) * 65535.).round() as u16
        );
    }
    c.gamma = 100;
    assert!(c.profile().neutral());
    c.night.tuning.shadows = 10;
    assert!(!c.profile().neutral());
    assert!(c.save_night("test", false).is_err());
    c.choose_night(2);
    c.night.tuning.offsets[1][4] = 3;
    c.save_night("Field test", true)?;
    assert!(c.save_night("field TEST", true).is_err());
    let saved = c.profile();
    c.gamma = 180;
    c.bind(
        6,
        Key {
            code: 0x75,
            mods: 0,
        },
    );
    let mut loaded: Config = toml::from_str(&toml::to_string_pretty(&c)?)?;
    loaded.validate()?;
    assert_eq!(loaded.bindings().nth(6), c.bindings().nth(6));
    assert_eq!(loaded.gamma, 180);
    loaded.cycle_night(false);
    assert_eq!(loaded.profile(), factory(0));
    loaded.cycle_night(true);
    assert_eq!(loaded.profile(), saved);
    loaded.gamma = 177;
    loaded.save_night("Second", false)?;
    assert_eq!(loaded.night.count(), BUILTINS + 1);
    assert_eq!(loaded.night.profile(BUILTINS).gamma, 177);
    Ok(())
}

#[test]
fn rejects_bad_imports_and_duplicate_hotkeys() {
    let mut c = Config::default();
    c.bind(7, c.keys[0]);
    assert!(c.validate().is_err());
    c.bind(7, Key::default());
    c.night.selected = BUILTINS;
    assert!(c.validate().is_err());
    c.choose_night(0);
    c.night.tuning.offsets[0][0] = 1;
    assert!(c.validate().is_err());
    c.choose_night(0);
    c.save_night("Test", true).unwrap();
    Arc::make_mut(&mut c.night.presets)[0].profile.tuning.rgb[2] = 101;
    assert!(c.validate().is_err());
}
