mod config;

use config::PROFILES;
use hidapi::{HidApi, HidDevice};
use std::{fs, fmt, env};
use std::path::PathBuf;
use std::str::FromStr;
use std::io::Write;


const VENDOR_ID: u16 = 0x352D;
const USAGE_PAGE: u16 = 0xFF00;
const USAGE: &'static str = "usage: drunkdeer [status|toggle|list|<profile>]";

#[derive(Debug)]
enum Command {
    Help,
    Status,
    List,
    Toggle,
    Profile(String),
}

#[derive(Debug, Clone, Copy)]
struct Profile {
    name: &'static str,
    rapid_trigger: bool,
    actuation: f32,
    rt_down: f32,
    rt_up: f32,
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f,
            "{}\n\
             --------------------\n\
             Rapid Trigger: {}\n\
             Actuation:     {}\n\
             Down sens:     {}\n\
             Up sens:       {}",
             self.name, self.rapid_trigger,
             self.actuation, self.rt_down, self.rt_up
             )
    }
}

impl FromStr for Command {
    type Err = ();

    fn from_str(input: &str) -> Result<Command, Self::Err> {
        match input.to_lowercase().as_str() {
            "help" | "--help" | "-h" | "-help" => Ok(Command::Help),
            "status" => Ok(Command::Status),
            "toggle" => Ok(Command::Toggle),
            "list"   => Ok(Command::List),
            profile  => Ok(Command::Profile(profile.to_string())),
        }

    }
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

fn get_current_profile() -> Option<&'static Profile> {
    let path = get_profile_path();
    if path.exists() {
        // read profile name from state file
        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(err) => {
                eprintln!("Error: Could not read from {:?}: {err}", path);
                std::process::exit(1);
            }
        };
        let profile_name = content.trim();
        let profile = PROFILES.iter().find(|p| p.name == profile_name);
        // non existent profile treated similar to no state file
        if profile.is_none() {
            let default = PROFILES[0].name;
            let mut f = fs::File::create(&path).expect("Cant open profile file");
            write!(f, "{default}").unwrap();
        }

        profile
    } else {
        // default to first profile and write it to state file
        let default = PROFILES[0].name;
        let mut f = fs::File::create(&path).expect("Cant create profile file");
        write!(f, "{default}").unwrap();
        None
    }
}

fn apply_profile(profile: &Profile) {
    let api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        },
    };
    let device = open_keyboard_device(&api);

    // Write profile to profile state file
    let path = get_profile_path();
    let mut f = fs::File::create(&path).expect("Cant open profile file");
    write!(f, "{}", profile.name).unwrap();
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

fn list_profiles() {
    println!("Profiles:");
    for p in PROFILES {
        println!("- {}", p.name);
    }
}

fn main() {
    let mut args = std::env::args();
    _ = args.next();
    let cmd: Command = match args.next() {
        Some(arg) => {
            // we treat any string not a command as profile name so no error here
            arg.parse().unwrap()
        },
        // With no args we show usage and also the status
        None => {
            eprintln!("{}\n", USAGE);
            Command::Status
        }
    };
    
    let current_profile = get_current_profile();
    let profile = match cmd {
        Command::Profile(ref name) => {
            PROFILES.iter().find(|p| p.name == name).unwrap_or_else(|| {
                eprintln!("Error: profile '{name}' does not exist.");
                list_profiles();
                std::process::exit(1);
            })
        },
        Command::Toggle => {
            // If there is a current profile we find first one with opposite rapid trigger setting.
            // If no opposite rt we just return current. Default to first profile if no current
            // profile is set
            current_profile.and_then(|current| {
                PROFILES.iter().find(|p| p.rapid_trigger != current.rapid_trigger).or(Some(current))
            }).unwrap_or(&PROFILES[0])
        },
        _ => current_profile.unwrap_or(&PROFILES[0]),
    };

    match cmd {
        Command::Help    => println!("{}", USAGE),
        Command::Status  => println!("{}", profile),
        Command::List    => list_profiles(),
        Command::Toggle | Command::Profile(_) =>
            apply_profile(profile),
    }
}
