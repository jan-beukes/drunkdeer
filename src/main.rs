mod config;
use hidapi::{HidApi, HidDevice};
use std::{fs, fmt, env};
use std::path::PathBuf;
use std::str::FromStr;
use std::io::Write;

const VENDOR_ID: u16 = 0x352D;
const USAGE_PAGE: u16 = 0xFF00;

#[derive(Debug)]
enum Command {
    On,
    Off,
    Status,
    Toggle,
}

#[derive(Debug)]
struct Profile {
    rapid_trigger: bool,
    actuation: f32,
    rt_down: f32,
    rt_up: f32,
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f,
            "Rapid Trigger: {}\n\
             Actuation:     {}\n\
             Down sens:     {}\n\
             Up sens:       {}",
             self.rapid_trigger, self.actuation, self.rt_down, self.rt_up)
        
    }
}

impl FromStr for Command {
    type Err = ();

    fn from_str(input: &str) -> Result<Command, Self::Err> {
        match input.to_lowercase().as_str() {
            "on" => Ok(Command::On),
            "off" => Ok(Command::Off),
            "status" => Ok(Command::Status),
            "toggle" => Ok(Command::Toggle),
            _ => Err(()),
        }

    }
}

fn apply_profile(profile: Profile, device: &HidDevice) {
    _ = profile;
    _ = device;

}

fn get_profile_path() -> PathBuf {
    let mut path = match env::var("XDG_DATA_HOME") {
        Ok(dir) => PathBuf::from(dir),
        _ => env::home_dir().unwrap().join(".local/share"),
    };
    path.push("drunkdeer");
    path.push("state");
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    return path;
}

fn get_current_profile() -> (String, bool) {
    let path = get_profile_path();
    let mut current = String::from("off");
    let mut existed = true;
    if path.exists() {
        match fs::read_to_string(&path) {
            Ok(content) => current = content,
            Err(err) => {
                eprintln!("Error: Could not read from {:?}: {err}", path);
                std::process::exit(1);
            }
        }
        current = current.trim().to_string();
        if current != "on" && current != "off" {
            existed = false;
            current = String::from("off");
            eprintln!("Invalid state found in {:?}, resetting to normal", path);
            let mut f = fs::File::create(&path).expect("Cant open file");
            write!(f, "{current}").unwrap();
        }
    } else {
        existed = false;
        let mut f = fs::File::create(&path).expect("Cant create file");
        write!(f, "{current}").unwrap();
    }

    return (current, existed);
}

fn open_keyboard_device(api: &HidApi) -> HidDevice {
    // Get first drunkdeer keyboard and we take the device which is for configuring keyboard which
    // will be interface 1 or possibly 0xFF00 usage page
    let device_info = api.device_list()
        .filter(|d| d.vendor_id() == VENDOR_ID)
        .filter(|d| d.usage_page() == USAGE_PAGE || d.interface_number() == 1)
        .next()
        .expect("No Drunkdeer keyboard found");

    let device = match device_info.open_device(&api) {
        Ok(dev) => dev,
        Err(err) => {
            eprintln!("Error: could not open device: {err}");
            std::process::exit(1);
        }
    };

    return device;
}

fn main() {
    let mut args = std::env::args();
    _ = args.next();
    let cmd: Command = match args.next() {
        Some(arg) => {
            arg.parse().unwrap_or_else(|_| {
                println!("usage: drunkdeer [on|off|toggle|status]");
                std::process::exit(1);
            })
        },
        None => Command::Toggle,
    };

    let api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        },
    };

    let device = open_keyboard_device(&api);
    let (current, existed) = get_current_profile();
    let profile: Profile;
    let next_profile: Profile;
    if current == "on" {
        profile = config::RT_PROFILE;
        next_profile = config::NORMAL_PROFILE;
    } else {
        profile = config::NORMAL_PROFILE;
        next_profile = config::RT_PROFILE;
    }

    match cmd {
        Command::Status => println!("{profile}"),
        Command::Off    => apply_profile(config::NORMAL_PROFILE, &device),
        Command::On     => apply_profile(config::RT_PROFILE, &device),
        Command::Toggle => {
            // If the profile state did not exist we just
            // set to the default which will be normal
            if existed {
                apply_profile(next_profile, &device);
            } else {
                apply_profile(profile, &device);
            }
        }
    }

}
