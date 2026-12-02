use super::*;

#[test]
fn capture_waits_for_release_and_never_steals_a_preexisting_release() {
    let capture = Capture::default();
    assert_eq!(capture.start(), Err(CaptureError::Unavailable));
    capture.set_available(true);
    capture.set_window_active(true);
    let token = capture.start().unwrap();
    assert!(!capture.intercept(KeyCode::KEY_LEFTSHIFT, false));
    assert!(capture.intercept(KeyCode::BTN_SIDE, true));
    assert!(capture.poll(token).is_none());
    assert!(capture.intercept(KeyCode::BTN_SIDE, false));
    assert_eq!(
        capture.poll(token),
        Some(CaptureOutcome::Key {
            vk: KeyCode::BTN_SIDE.code(),
            key: Some("mouse_x1".into()),
        })
    );
    let token = capture.start().unwrap();
    assert!(capture.intercept(KeyCode::KEY_A, true));
    capture.set_window_active(false);
    assert_eq!(capture.poll(token), Some(CaptureOutcome::Cancelled));
    assert!(capture.intercept(KeyCode::KEY_A, false));
}
