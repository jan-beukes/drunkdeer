use crate::Profile;

pub const PROFILES: &[Profile] = &[
    Profile {
        name: "normal",
        rapid_trigger: false,
        actuation: 1.8,
        rt_down: 0.0,
        rt_up: 0.0,
    },
    Profile {
        name: "rt",
        rapid_trigger: true,
        actuation: 0.9,
        rt_down: 0.4,
        rt_up: 0.4,
    },
];

const _: () = assert!(PROFILES.len() > 0);
