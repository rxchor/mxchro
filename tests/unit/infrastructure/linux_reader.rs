use super::*;
const BTN_BACK: KeyCode = KeyCode::BTN_BACK;
const BTN_SIDE: KeyCode = KeyCode::BTN_SIDE;
const KEY_F1: KeyCode = KeyCode::KEY_F1;

#[test]
fn repeats_and_overlapping_physical_keys_only_produce_aggregate_edges() {
    let mut left = HashSet::new();
    let mut right = HashSet::new();
    let mut aggregate = HashMap::new();
    assert_eq!(
        edge(&mut left, &mut aggregate, KEY_F1, 1),
        Some((KEY_F1, true))
    );
    assert_eq!(edge(&mut left, &mut aggregate, KEY_F1, 2), None);
    assert_eq!(edge(&mut left, &mut aggregate, KEY_F1, 1), None);
    assert_eq!(edge(&mut right, &mut aggregate, KEY_F1, 1), None);
    assert_eq!(edge(&mut left, &mut aggregate, KEY_F1, 0), None);
    assert_eq!(
        edge(&mut right, &mut aggregate, KEY_F1, 0),
        Some((KEY_F1, false))
    );
    assert!(aggregate.is_empty());

    assert_eq!(
        edge(&mut left, &mut aggregate, BTN_BACK, 1),
        Some((BTN_SIDE, true))
    );
    assert_eq!(edge(&mut left, &mut aggregate, BTN_SIDE, 1), None);
    assert_eq!(edge(&mut left, &mut aggregate, BTN_BACK, 0), None);
    assert_eq!(
        edge(&mut left, &mut aggregate, BTN_SIDE, 0),
        Some((BTN_SIDE, false))
    );
}

#[test]
fn linux_catalog_has_unique_round_trips_and_preserves_meta_names() {
    use crate::core::ports::InputBackend;
    let input = LinuxInput::new();
    let mut codes = HashSet::new();
    for name in input.strings_vec() {
        let code = input.string_to_vk(&name).unwrap();
        assert!(codes.insert(code), "ambiguous code for {name}");
        assert_eq!(input.vk_to_string(&code), Some(name.as_str()));
    }
    assert_eq!(
        input.string_to_vk("win_left"),
        Some(KeyCode::KEY_LEFTMETA.code())
    );
    assert_eq!(input.string_to_vk("shift"), None);
}
