use super::*;

#[test]
fn virtual_release_is_emitted_only_when_the_last_macro_releases() {
    let mut held = HeldKeys::default();
    let key = KeyCode::KEY_LEFTMETA;
    assert!(held.update(1, key, true));
    assert!(!held.update(1, key, true));
    assert!(!held.update(2, key, true));
    assert!(!held.update(3, key, false));
    assert!(!held.update(1, key, false));
    assert!(held.update(2, key, false));
    assert!(!held.update(2, key, false));
    assert!(held.0.is_empty());
}
