use super::*;

#[test]
fn each_status_has_its_own_label() {
    assert_eq!(status_key(DriveStatus::Impounded), "RAP_VD_IMPOUNDED");
    assert_eq!(status_key(DriveStatus::ConfirmedToDrive), "RAP_VD_CONFIRMED_TO_DRIVE");
    assert_eq!(status_key(DriveStatus::SuspectedToDrive), "RAP_VD_SUSPECTED_TO_DRIVE");
}

#[test]
fn a_header_line_shows_the_car_name_as_it_is() {
    assert_eq!(car_text(Some("PORSCHE 911 TURBO")), "PORSCHE 911 TURBO");
}
