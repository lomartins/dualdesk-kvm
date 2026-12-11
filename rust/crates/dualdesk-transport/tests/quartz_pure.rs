//! Pure rules of the CoreGraphics inventory (any platform, no FFI).

use dualdesk_transport::quartz::{inventory, DisplayRow, InventoryError, MAX_DISPLAYS};

fn row(id: u32) -> DisplayRow {
    DisplayRow {
        id,
        builtin: id == 1,
        vendor: 10,
        model: 20,
        serial: 30 + id,
        active: true,
        asleep: false,
        wide: 1920,
        high: 1080,
    }
}

#[test]
fn rows_are_sorted_by_id_and_only_listed_ids_are_queried() {
    let got = inventory(
        |ids| {
            ids[..3].copy_from_slice(&[9, 1, 5]);
            (0, 3)
        },
        row,
    )
    .unwrap();
    assert_eq!(got.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 5, 9]);
    assert!(got[0].builtin && !got[1].builtin);
}

#[test]
fn error_empty_or_possibly_truncated_listing_is_refused() {
    let never = |_| panic!("no display may be queried");
    assert_eq!(
        inventory(|_| (1, 2), never),
        Err(InventoryError::Unavailable)
    );
    assert_eq!(
        inventory(|_| (0, 0), never),
        Err(InventoryError::Unavailable)
    );
    assert_eq!(
        inventory(|_| (0, MAX_DISPLAYS as u32), never),
        Err(InventoryError::Unavailable)
    );
    assert_eq!(
        inventory(|_| (0, 4000), never),
        Err(InventoryError::Unavailable)
    );
    assert_eq!(
        InventoryError::Unavailable.to_string(),
        "online inventory unavailable or truncated"
    );
}
