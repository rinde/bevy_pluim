//! Scenario tests of `FilterCombo`.

use crate::{ComboKind, a_capped_popup_moves_above_once_it_fits_there};

#[test]
fn a_capped_filter_combo_popup_moves_above_once_the_window_has_grown() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, false);
}

#[test]
fn a_filter_combo_popup_opens_above_after_being_capped_while_open_before() {
    a_capped_popup_moves_above_once_it_fits_there(ComboKind::Filter, true);
}
