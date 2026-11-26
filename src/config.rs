use crate::Profile;

pub const NORMAL_PROFILE: Profile = Profile {
    rapid_trigger: false,
    actuation: 1.8,
    rt_down: 0.0,
    rt_up: 0.0,
};

pub const RT_PROFILE: Profile = Profile {
    rapid_trigger: true,
    actuation: 0.9,
    rt_down: 0.4,
    rt_up: 0.4,
};

