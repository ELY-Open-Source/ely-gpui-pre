use wayland_client::globals::Global;

/// The first `wl_seat` in `globals` at a usable version, as its name and bind version.
pub(crate) fn first_seat(globals: &[Global]) -> Option<(u32, u32)> {
    globals
        .iter()
        .filter(|global| global.interface == "wl_seat")
        .find_map(|global| match wl_seat_version(global.version) {
            Ok(version) => Some((global.name, version)),
            Err(err) => {
                log::warn!("wayland: skipping wl_seat {}: {err}", global.name);
                None
            }
        })
}

/// The count of the seat bind that made a Wayland object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SeatGeneration(u64);

/// Which seat bind is current; objects from any other are retired.
#[derive(Default)]
pub(crate) struct SeatGenerations {
    last: SeatGeneration,
    bound: Option<SeatGeneration>,
}

impl SeatGenerations {
    pub(crate) fn attach(&mut self) -> SeatGeneration {
        self.last = SeatGeneration(self.last.0 + 1);
        self.bound = Some(self.last);
        self.last
    }

    pub(crate) fn detach(&mut self) {
        self.bound = None;
    }

    pub(crate) fn bound(&self) -> Option<SeatGeneration> {
        self.bound
    }

    pub(crate) fn is_bound(&self, made_by: SeatGeneration) -> bool {
        self.bound == Some(made_by)
    }
}

fn wl_seat_version(version: u32) -> anyhow::Result<u32> {
    // We rely on the wl_pointer.frame event
    const WL_SEAT_MIN_VERSION: u32 = 5;
    const WL_SEAT_MAX_VERSION: u32 = 9;

    if version < WL_SEAT_MIN_VERSION {
        anyhow::bail!(
            "wl_seat below required version: {} < {}",
            version,
            WL_SEAT_MIN_VERSION
        );
    }

    Ok(version.clamp(WL_SEAT_MIN_VERSION, WL_SEAT_MAX_VERSION))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn global(name: u32, interface: &str, version: u32) -> Global {
        Global {
            name,
            interface: interface.to_string(),
            version,
        }
    }

    // Hyprland's own seat is name 1; cua-hyprland-plugin adds 74 and 75 (#220).
    fn hyprland_with_cua() -> Vec<Global> {
        vec![
            global(1, "wl_seat", 9),
            global(2, "wl_output", 4),
            global(74, "wl_seat", 9),
            global(75, "wl_seat", 9),
        ]
    }

    #[test]
    fn of_three_seats_the_first_listed_is_chosen() {
        assert_eq!(first_seat(&hyprland_with_cua()), Some((1, 9)));
    }

    #[test]
    fn with_the_bound_seat_removed_the_next_listed_is_chosen() {
        let mut globals = hyprland_with_cua();
        globals.retain(|global| global.name != 1);
        assert_eq!(first_seat(&globals), Some((74, 9)));
    }

    #[test]
    fn with_no_seat_listed_none_is_chosen() {
        let mut globals = hyprland_with_cua();
        globals.retain(|global| global.interface != "wl_seat");
        assert_eq!(first_seat(&globals), None);
    }

    #[test]
    fn a_seat_below_version_5_is_never_chosen() {
        let globals = [global(1, "wl_seat", 4), global(3, "wl_seat", 7)];
        assert_eq!(first_seat(&globals), Some((3, 7)));
        assert_eq!(first_seat(&globals[..1]), None);
    }

    #[test]
    fn version_5_is_enough() {
        assert_eq!(first_seat(&[global(1, "wl_seat", 5)]), Some((1, 5)));
    }

    #[test]
    fn the_bind_version_is_capped_at_9() {
        assert_eq!(first_seat(&[global(1, "wl_seat", 10)]), Some((1, 9)));
    }

    #[test]
    fn objects_of_the_bound_seat_are_current() {
        let mut generations = SeatGenerations::default();
        let first = generations.attach();
        assert!(generations.is_bound(first));
        assert_eq!(generations.bound(), Some(first));
    }

    #[test]
    fn objects_of_a_released_seat_are_retired() {
        let mut generations = SeatGenerations::default();
        let first = generations.attach();
        generations.detach();
        assert!(!generations.is_bound(first));
        assert_eq!(generations.bound(), None);
    }

    #[test]
    fn objects_of_the_old_seat_stay_retired_after_the_next_is_bound() {
        let mut generations = SeatGenerations::default();
        let first = generations.attach();
        generations.detach();
        let second = generations.attach();
        assert!(!generations.is_bound(first));
        assert!(generations.is_bound(second));
    }
}
