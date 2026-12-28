//! The car driven into an auto shop stays as it is while the showroom shows the previews, and is dressed once at the end.

use super::checkout_tests::{CareerShop, career_shop};
use super::*;
use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::viewer::Scene;
use nfsmw_data::car::customization::Category as Part;

const BLUE: [u8; 3] = [12, 120, 240];
const RED: [u8; 3] = [220, 40, 30];

fn driven_meshes(scene: &WorldScene) -> Vec<blackbox_gfx::MeshHandle> {
    scene.players.lead().unwrap().test_meshes()
}

fn driven_paint(scene: &WorldScene) -> [u8; 3] {
    scene.players.lead().unwrap().test_model().paint.as_ref().unwrap().rgb
}

/// Opens the shop on its room, as the menus do.
fn open(scene: &mut WorldScene, renderer: &mut NullBackend) {
    scene.begin_garage(renderer).unwrap();
    scene.garage_view(renderer, crate::garage::View::Customization, "customize_customizemain").unwrap();
}

#[test]
#[ignore = "requires the installed game"]
fn installed_shop_previews_dress_the_driven_car_once_when_they_are_kept() {
    let CareerShop { mut scene, mut renderer, handle, baseline, _scratch, .. } = career_shop("driven-car");
    open(&mut scene, &mut renderer);
    let catalog = scene.garage.selected().unwrap().parts.clone().unwrap();
    let stock = driven_meshes(&scene);
    let stock_paint = driven_paint(&scene);

    // Steps change only the car on show; the selection, its numbers and the quote follow as before.
    let mut cart = baseline.clone();
    cart.parts.parts[Part::Hood as usize] = Some(catalog.choices[Part::Hood as usize][0].hash);
    cart.parts.parts[Part::Paint as usize] = Some(catalog.choices[Part::Paint as usize][0].hash);
    cart.color = Some(RED);
    scene.preview_garage(&mut renderer, cart.clone()).unwrap();
    assert_eq!((&scene.garage.applied, &scene.garage.draft), (&cart, &cart));
    assert!(scene.garage.shop_total.is_some_and(|total| total > 0));
    cart.performance = scene.garage.selected().unwrap().performance.maximum();
    scene.preview_garage(&mut renderer, cart.clone()).unwrap();
    let maximum_rpm = scene.garage.gauge_max_rpm;
    let physics = scene.physics.car_with_customization("cobaltss", cart.performance, &cart.parts).unwrap();
    assert_eq!(maximum_rpm, physics.spec.engine.max_rpm);
    cart.color = Some(BLUE);
    scene.preview_garage(&mut renderer, cart.clone()).unwrap();
    assert_eq!(scene.garage.gauge_max_rpm, maximum_rpm, "a paint step keeps the numbers of the cart");
    assert_eq!(driven_meshes(&scene), stock);
    assert_eq!(driven_paint(&scene), stock_paint);

    // A selection that cannot be fitted is reported and changes nothing.
    let mut bad = cart.clone();
    bad.parts.parts[Part::Hood as usize] = Some(0x0BAD_0BAD);
    let shown = scene.garage.gauge_has_turbo;
    assert!(scene.preview_garage(&mut renderer, bad).is_err());
    assert_eq!((&scene.garage.applied, &scene.garage.draft), (&cart, &cart));
    assert_eq!((scene.garage.gauge_max_rpm, scene.garage.gauge_has_turbo), (maximum_rpm, shown));
    assert_eq!(scene.garage.worn(), &baseline);

    // The purchase dresses the driven car, once.
    handle.with(|career| career.settings.cash = 1_000_000);
    scene.confirm_garage(&mut renderer, cart.clone()).unwrap();
    let bought = driven_meshes(&scene);
    assert!(bought.iter().all(|mesh| !stock.contains(mesh)));
    assert_eq!(driven_paint(&scene), BLUE);
    assert_eq!(scene.players.lead().unwrap().performance, cart.performance);
    assert_eq!(scene.garage.worn(), &cart);
    // The shop stays open on the purchase, and leaving it has nothing left to do.
    scene.begin_garage(&mut renderer).unwrap();
    scene.preview_garage(&mut renderer, cart.clone()).unwrap();
    scene.cancel_garage(&mut renderer).unwrap();
    assert_eq!(driven_meshes(&scene), bought);
    assert_eq!(scene.garage.applied, cart);
    scene.close(&mut renderer);
}

#[test]
#[ignore = "requires the installed game"]
fn installed_shop_left_without_a_purchase_leaves_the_driven_car_untouched() {
    let CareerShop { mut scene, mut renderer, handle, baseline, profiles, _scratch, .. } = career_shop("driven-cancel");
    open(&mut scene, &mut renderer);
    let stock = driven_meshes(&scene);
    let car = scene.garage.selected().unwrap();
    let mut painted = baseline.clone();
    painted.parts.parts[Part::Paint as usize] = Some(car.parts.as_ref().unwrap().choices[Part::Paint as usize][0].hash);
    painted.color = Some(RED);
    painted.performance = car.performance.maximum();
    scene.preview_garage(&mut renderer, painted.clone()).unwrap();
    scene.cancel_garage(&mut renderer).unwrap();
    assert!(scene.garage_backdrop.is_none() && scene.career.garage.is_none());
    assert_eq!(scene.garage.applied, baseline);
    assert_eq!(scene.garage.worn(), &baseline);
    assert_eq!(scene.players.lead().unwrap().performance, baseline.performance);
    assert_eq!(driven_meshes(&scene), stock, "nothing was rebuilt");

    // A purchase that cannot be saved keeps the cart open; leaving then takes the parts off again.
    open(&mut scene, &mut renderer);
    scene.preview_garage(&mut renderer, painted.clone()).unwrap();
    let file = profiles.path("GARAGETEST");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let cash = handle.with(|career| career.cash());
    let refused = scene.confirm_garage(&mut renderer, painted.clone()).unwrap_err();
    assert!(refused.to_string().contains("was not saved"), "{refused:#}");
    assert_eq!(handle.with(|career| career.cash()), cash);
    assert_eq!(scene.garage.applied, painted);
    assert_eq!(scene.garage.worn(), &painted);
    scene.cancel_garage(&mut renderer).unwrap();
    assert_eq!((&scene.garage.applied, scene.garage.worn()), (&baseline, &baseline));
    assert_ne!(driven_paint(&scene), RED);

    // Without a showroom the driven car is the one on show and follows each step.
    scene.begin_garage(&mut renderer).unwrap();
    scene.preview_garage(&mut renderer, painted.clone()).unwrap();
    assert_eq!(driven_paint(&scene), RED);
    assert_eq!(scene.garage.worn(), &painted);
    scene.cancel_garage(&mut renderer).unwrap();
    assert_ne!(driven_paint(&scene), RED);

    // A developer change while the showroom is up goes to the driven car with everything shown so far.
    open(&mut scene, &mut renderer);
    scene.preview_garage(&mut renderer, painted.clone()).unwrap();
    let blue = Selection { color: Some(BLUE), ..painted };
    scene.apply_garage(&mut renderer, blue.clone()).unwrap();
    assert_eq!(driven_paint(&scene), BLUE);
    assert_eq!(scene.garage.worn(), &blue);
    // The world is closed with the shop still open: the world goes, so nothing is dressed.
    scene.preview_garage(&mut renderer, baseline.clone()).unwrap();
    scene.update(&mut renderer, &ActionState::default(), 1.0 / 60.0);
    scene.close(&mut renderer);
    assert!(renderer.mesh_labels.is_empty(), "{:?}", renderer.mesh_labels);
}
