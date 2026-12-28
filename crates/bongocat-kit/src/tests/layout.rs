use crate::layout::full_placements;
use crate::*;
use bongocat_input::MouseButton;
use std::collections::BTreeSet;

#[test]
fn full_layout_uses_every_key_code_exactly_once() {
    let keys: Vec<KeyCode> = full_placements(KeyboardSize::Full)
        .into_iter()
        .map(|placement| placement.key)
        .collect();
    assert_eq!(keys.len(), 104);
    assert_eq!(keys.len(), KeyCode::ALL.len());
    let unique: BTreeSet<KeyCode> = keys.iter().copied().collect();
    assert_eq!(unique.len(), 104);
    for key in KeyCode::ALL {
        assert!(unique.contains(key), "{key} missing from the full layout");
    }
}

#[test]
fn keyboard_templates_have_expected_bounds_counts_and_no_overlap() {
    let expected = [
        (KeyboardSize::Sixty, 61, 15.0, 5.0),
        (KeyboardSize::SixtyFive, 67, 16.0, 5.0),
        (KeyboardSize::SeventyFive, 82, 16.0, 6.0),
        (KeyboardSize::Tenkeyless, 87, 18.25, 6.0),
        (KeyboardSize::Full, 104, 22.5, 6.0),
    ];
    for (size, count, width, height) in expected {
        let placements = full_placements(size);
        assert_eq!(placements.len(), count, "{size:?}");
        assert_eq!(size.unit_width(), width);
        assert_eq!(size.unit_height(), height);
        let min_x = placements.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let min_y = placements.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let max_x = placements
            .iter()
            .map(|p| p.x + p.width)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = placements
            .iter()
            .map(|p| p.y + p.height)
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(min_x, 0.0, "{size:?} min x");
        assert_eq!(min_y, 0.0, "{size:?} min y");
        assert!((max_x - width).abs() < 1e-4, "{size:?} width {max_x}");
        assert!((max_y - height).abs() < 1e-4, "{size:?} height {max_y}");
        let unique: BTreeSet<KeyCode> = placements.iter().map(|p| p.key).collect();
        assert_eq!(unique.len(), placements.len(), "{size:?} duplicate key");
        for (index, a) in placements.iter().enumerate() {
            assert!(
                a.x >= 0.0
                    && a.y >= 0.0
                    && a.x + a.width <= width + 1e-4
                    && a.y + a.height <= height + 1e-4,
                "{size:?} {} out of bounds",
                a.key
            );
            for b in &placements[index + 1..] {
                let overlap_x = a.x < b.x + b.width - 1e-4 && b.x < a.x + a.width - 1e-4;
                let overlap_y = a.y < b.y + b.height - 1e-4 && b.y < a.y + a.height - 1e-4;
                assert!(
                    !(overlap_x && overlap_y),
                    "{size:?} {} overlaps {}",
                    a.key,
                    b.key
                );
            }
        }
    }
}

#[test]
fn geometry_normalizes_visible_zones_inside_the_unit_square() {
    let layout = KeyboardLayout::default();
    let geometry = KeyboardGeometry::from_layout(&layout);
    assert_eq!(geometry.size, KeyboardSize::Sixty);
    assert_eq!(geometry.zones().len(), 61);
    assert!((geometry.width_units - 15.0).abs() < 1e-4);
    assert!((geometry.height_units - 5.0).abs() < 1e-4);
    assert!((geometry.aspect_ratio - 3.0).abs() < 1e-4);
    for zone in geometry.zones() {
        let rect = zone.rect;
        assert!(
            rect.x >= 0.0
                && rect.y >= 0.0
                && rect.right() <= 1.0 + 1e-4
                && rect.bottom() <= 1.0 + 1e-4,
            "{zone:?}"
        );
        assert_eq!(zone.label, zone.key.label());
    }
    let w = geometry.zone_for(KeyCode::KeyW).expect("W zone");
    let a = geometry.zone_for(KeyCode::KeyA).expect("A zone");
    assert!(w.rect.y < a.rect.y);
    assert!((w.rect.x - 2.5 / 15.0).abs() < 1e-4);
    assert!((w.rect.width - 1.0 / 15.0).abs() < 1e-4);
    assert!((w.rect.height - 1.0 / 5.0).abs() < 1e-4);
    assert!(geometry.zone_for(KeyCode::F5).is_none());
    assert_eq!(geometry.keys().count(), 61);
}

#[test]
fn row_toggles_and_gaming_cluster_filter_keys() {
    let mut layout = KeyboardLayout {
        visible: true,
        size: KeyboardSize::Full,
        show_function_row: true,
        show_number_row: true,
        gaming_cluster: false,
        custom_picture: None,
        placement: Placement::new(5, 48, 78),
    };
    let full = KeyboardGeometry::from_layout(&layout);
    assert_eq!(full.zones().len(), 104);
    layout.show_function_row = false;
    let without_function = KeyboardGeometry::from_layout(&layout);
    assert_eq!(without_function.zones().len(), 88);
    assert!(without_function.zone_for(KeyCode::Escape).is_none());
    assert!(without_function.zone_for(KeyCode::F1).is_none());
    assert!(without_function.zone_for(KeyCode::PrintScreen).is_none());
    assert!(without_function.zone_for(KeyCode::KeyA).is_some());
    layout.show_number_row = false;
    let without_rows = KeyboardGeometry::from_layout(&layout);
    assert_eq!(without_rows.zones().len(), 74);
    assert!(without_rows.zone_for(KeyCode::Num1).is_none());
    assert!(without_rows.zone_for(KeyCode::BackQuote).is_none());
    assert!(without_rows.zone_for(KeyCode::Backspace).is_none());
    assert!(without_rows.zone_for(KeyCode::Kp1).is_some());
    assert!(without_rows.zone_for(KeyCode::Insert).is_some());
    layout.gaming_cluster = true;
    let cluster = KeyboardGeometry::from_layout(&layout);
    let keys: BTreeSet<KeyCode> = cluster.keys().collect();
    let expected: BTreeSet<KeyCode> = GAMING_CLUSTER_KEYS.into_iter().collect();
    assert_eq!(keys, expected);
    assert_eq!(cluster.zones().len(), 7);
    assert!((cluster.aspect_ratio - 2.5).abs() < 1e-4);
    for zone in cluster.zones() {
        let rect = zone.rect;
        assert!(
            rect.x >= 0.0
                && rect.y >= 0.0
                && rect.right() <= 1.0 + 1e-4
                && rect.bottom() <= 1.0 + 1e-4,
            "{zone:?}"
        );
    }
}

#[test]
fn hiding_rows_keeps_the_board_box_and_key_positions() {
    let mut layout = KeyboardLayout {
        custom_picture: Some("input/keyboard.png".to_owned()),
        ..KeyboardLayout::default()
    };
    let full = KeyboardGeometry::from_layout(&layout);
    layout.show_number_row = false;
    let sparse = KeyboardGeometry::from_layout(&layout);
    assert_eq!(sparse.width_units, full.width_units);
    assert_eq!(sparse.height_units, full.height_units);
    assert_eq!(sparse.aspect_ratio, full.aspect_ratio);
    assert_eq!(sparse.zone_for(KeyCode::KeyA), full.zone_for(KeyCode::KeyA));
    assert!(sparse.zone_for(KeyCode::Num1).is_none());
    assert_eq!(sparse.zones().len(), 61 - 14);

    let mut tall = KeyboardLayout {
        visible: true,
        size: KeyboardSize::SeventyFive,
        show_function_row: true,
        show_number_row: true,
        gaming_cluster: false,
        custom_picture: None,
        placement: Placement::new(5, 48, 78),
    };
    let with_function = KeyboardGeometry::from_layout(&tall);
    tall.show_function_row = false;
    let without_function = KeyboardGeometry::from_layout(&tall);
    assert_eq!(with_function.aspect_ratio, without_function.aspect_ratio);
    assert_eq!(
        with_function.zone_for(KeyCode::KeyQ),
        without_function.zone_for(KeyCode::KeyQ)
    );
    assert!(without_function.zone_for(KeyCode::F1).is_none());
    assert_eq!(without_function.zones().len(), 82 - 14);
}

#[test]
fn key_names_round_trip_and_hid_usages_match_the_runtime() {
    for &key in KeyCode::ALL {
        assert_eq!(KeyCode::from_name(key.name()), Some(key));
        assert_eq!(
            bongocat_input::PhysicalKey::from_hid_usage(key.hid_usage()).hid_usage(),
            key.hid_usage()
        );
    }
    assert_eq!(KeyCode::KeyW.hid_usage(), 0x1a);
    assert_eq!(KeyCode::F1.hid_usage(), 0x3a);
    assert_eq!(KeyCode::F12.hid_usage(), 0x45);
    assert_eq!(KeyCode::LeftArrow.hid_usage(), 0x50);
    assert_eq!(KeyCode::ControlLeft.hid_usage(), 0xe0);
    assert_eq!(KeyCode::from_name("KeyW"), Some(KeyCode::KeyW));
    assert_eq!(KeyCode::from_name("NotAKey"), None);
    assert_eq!(serde_json::to_string(&KeyCode::KeyW).unwrap(), "\"KeyW\"");
    assert_eq!(
        serde_json::from_str::<KeyCode>("\"KeyW\"").unwrap(),
        KeyCode::KeyW
    );
    assert!(serde_json::from_str::<KeyCode>("\"NotAKey\"").is_err());
}

#[test]
fn placement_derives_height_from_template_and_canvas_aspect() {
    let placement = Placement::new(5, 48, 78);
    let square = placement.rect(3.0, 1.0);
    assert!((square.x - 0.05).abs() < 1e-6);
    assert!((square.y - 0.48).abs() < 1e-6);
    assert!((square.width - 0.78).abs() < 1e-6);
    assert!((square.height - 0.26).abs() < 1e-6);
    let wide_canvas = placement.rect(3.0, 4.0 / 3.0);
    assert!((wide_canvas.height - 0.78 * (4.0 / 3.0) / 3.0).abs() < 1e-6);
    let mouse = MouseLayout::default()
        .placement
        .rect(MOUSE_TEMPLATE_ASPECT_RATIO, 1.0);
    assert!((mouse.width - 0.13).abs() < 1e-6);
    assert!((mouse.height - 0.13 / MOUSE_TEMPLATE_ASPECT_RATIO).abs() < 1e-4);
    Placement::new(0, 0, 5).validate("field").unwrap();
    for bad in [
        Placement::new(101, 0, 10),
        Placement::new(0, 101, 10),
        Placement::new(0, 0, 4),
        Placement::new(0, 0, 101),
    ] {
        assert_eq!(
            bad.validate("field").unwrap_err().code,
            KitDiagnostic::KitFieldOutOfRange
        );
    }
}

#[test]
fn mouse_template_zones_are_disjoint_inside_the_unit_square_and_map_buttons() {
    let template = mouse_template();
    assert_eq!(template.len(), 5);
    let mut zones = BTreeSet::new();
    for (index, zone) in template.iter().enumerate() {
        assert!(zones.insert(format!("{:?}", zone.zone)));
        let rect = zone.rect;
        assert!(
            rect.x >= 0.0
                && rect.y >= 0.0
                && rect.right() <= 1.0 + 1e-6
                && rect.bottom() <= 1.0 + 1e-6,
            "{zone:?}"
        );
        for other in &template[index + 1..] {
            assert!(!rect.overlaps(other.rect), "{zone:?} overlaps {other:?}");
        }
    }
    assert_eq!(
        mouse_zone_for_button(MouseButton::Left),
        Some(MouseZone::Left)
    );
    assert_eq!(
        mouse_zone_for_button(MouseButton::Right),
        Some(MouseZone::Right)
    );
    assert_eq!(
        mouse_zone_for_button(MouseButton::Middle),
        Some(MouseZone::Wheel)
    );
    assert_eq!(
        mouse_zone_for_button(MouseButton::Back),
        Some(MouseZone::Back)
    );
    assert_eq!(
        mouse_zone_for_button(MouseButton::Forward),
        Some(MouseZone::Forward)
    );
    assert_eq!(mouse_zone_for_button(MouseButton::Other(9)), None);
}
