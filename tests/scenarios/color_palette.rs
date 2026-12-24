//! Scenario tests of `ColorPalette`.

use bevy::prelude::*;
use bevy_pluim::list::ItemView;
use bevy_pluim::select::Item;
use bevy_stagecraft::{Scenario, Step, Target, resolve};

use crate::common::widgets_app;
use crate::image_target_app;
use crate::widgets_setup::WidgetsSetup;

#[test]
fn a_swatch_picked_under_the_pointer_keeps_its_hover_highlight_in_a_window_and_in_an_image() {
    // slate-50 is light on the light theme, so the border is darkened: 0.8 while selected and hovered, 0.6 after.
    let swatch = || {
        Target::nth(
            0,
            Target::within(Target::name("palette"), Target::component::<ItemView>()),
        )
    };
    let scenario = Scenario::new("pick the first swatch")
        .app_setup(WidgetsSetup::ColorPalette)
        .steps([Step::wait(2), Step::move_to(swatch()), Step::click()]);
    for mut app in [widgets_app(), image_target_app()] {
        let report = scenario.run_in(&mut app);
        assert!(report.passed(), "{:#?}", report.failures());

        let world = app.world();
        let view = resolve(world, &swatch()).unwrap().widget.unwrap();
        let item = world.get::<ItemView>(view).unwrap().item();
        let color = world.get::<Item<Color>>(item).unwrap().data;
        let square = *world.get::<Children>(view).unwrap().first().unwrap();
        let border = world.get::<BorderColor>(square).unwrap().top;
        assert_eq!(border, color.darker(0.8), "selected and hovered");
    }
}
