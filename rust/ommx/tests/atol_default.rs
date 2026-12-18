use ommx::{ATol, AtolError};
use serial_test::serial;
use std::sync::{Arc, Barrier};
use std::thread;

/// RAII guard that restores the process-global default `ATol` on drop.
struct RestoreDefaultAtol(f64);

impl RestoreDefaultAtol {
    fn capture() -> Self {
        Self(ATol::default().into_inner())
    }
}

impl Drop for RestoreDefaultAtol {
    fn drop(&mut self) {
        let _ = ATol::set_default(self.0);
    }
}

#[test]
#[serial]
fn set_default_updates_and_rejects_invalid_values() {
    let _guard = RestoreDefaultAtol::capture();

    ATol::set_default(1.0e-4).unwrap();
    assert_eq!(ATol::default().into_inner(), 1.0e-4);

    let err = ATol::set_default(0.0).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<AtolError>(),
        Some(AtolError::NonPositive { value }) if *value == 0.0
    ));
    assert_eq!(ATol::default().into_inner(), 1.0e-4);

    let err = ATol::set_default(-1.0e-6).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<AtolError>(),
        Some(AtolError::NonPositive { value }) if *value == -1.0e-6
    ));
    assert_eq!(ATol::default().into_inner(), 1.0e-4);

    let err = ATol::set_default(f64::NAN).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<AtolError>(),
        Some(AtolError::NaN)
    ));
    assert_eq!(ATol::default().into_inner(), 1.0e-4);

    ATol::set_default(f64::INFINITY).unwrap();
    assert_eq!(ATol::default().into_inner(), f64::INFINITY);
}

#[test]
#[serial]
fn set_default_is_visible_across_threads() {
    let _guard = RestoreDefaultAtol::capture();

    ATol::set_default(1.0e-5).unwrap();
    let updated = 2.5e-3;

    let write_done = Arc::new(Barrier::new(2));
    let reader_barrier = Arc::clone(&write_done);

    let reader = thread::spawn(move || {
        reader_barrier.wait();
        ATol::default().into_inner()
    });

    ATol::set_default(updated).unwrap();
    write_done.wait();

    assert_eq!(reader.join().unwrap(), updated);
}
