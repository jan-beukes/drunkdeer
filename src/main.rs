mod config;

use config::PROFILES;
use hidapi::{HidApi, HidDevice};
use std::{fs, fmt, env};
use std::path::PathBuf;
use std::str::FromStr;
use std::io::Write;
use std::time::Duration;

const VENDOR_ID: u16 = 0x352D;

// These values were optained by overriding the HIDDevice sendReport function to log the repordID and data before sending the report.
// see drunkdeer_log.js

// XXX: ALL OF THIS IS ONLY TESTED ON G65
const REPORT_ID: u8 = 4;
const CMD_SYSTEM: u8 = 0xA0;
const CMD_MODE_CONFIG: u8 = 0xB5;
const CMD_KEY_CONFIG: u8 = 0xB6;

const PARAM_SYNC: u8 = 0x02;
const PARAM_ACTUATION: u8 = 0x01;
const PARAM_RT_DOWN: u8 = 0x04;
const PARAM_RT_UP: u8 = 0x05;
// This is the mode config for rapid trigger
const RT_CONFIG_HEADER: &[u8] = &[REPORT_ID, CMD_MODE_CONFIG, 0x00, 0x1E, 0x01, 0x00, 0x00, 0x01, 0x01];

const TOTAL_KEYS: usize = 126;
const MAX_KEYS_PER_PACKET: usize = 59;

const WRITE_DELAY_MS: u64 = 20;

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

// Converts value in mm to tenths between 0 and 38 (0 to 3.8mm)
// the usb packets take distance in tenths of mm as a byte
fn to_tenths(mm: f32) -> u8 {
    (mm * 10.0).round().clamp(0.0, 38.0) as u8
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

fn build_packets(profile: &Profile) -> Vec<[u8; 64]> {
    let rt_val = profile.rapid_trigger as u8;
    let act_val = to_tenths(profile.actuation);
    let down_val = if profile.rapid_trigger { to_tenths(profile.rt_down) } else { 0 };
    let up_val = if profile.rapid_trigger { to_tenths(profile.rt_up) } else { 0 };

    let mut sync_packet = [0u8; 64];
    sync_packet[..3].copy_from_slice(&[REPORT_ID, CMD_SYSTEM, PARAM_SYNC]);

    let mut rt_mode_packet = [0u8; 64];
    rt_mode_packet[..RT_CONFIG_HEADER.len()].copy_from_slice(RT_CONFIG_HEADER);
    rt_mode_packet[RT_CONFIG_HEADER.len()] = rt_val;

    let mut packets = vec![sync_packet, rt_mode_packet];

    // Set each param for all 126 keys
    for (param, val) in [(PARAM_ACTUATION, act_val), (PARAM_RT_DOWN, down_val), (PARAM_RT_UP, up_val)] {
        let mut keys_packet = [0u8; 64];
        keys_packet[..4].copy_from_slice(&[REPORT_ID, CMD_KEY_CONFIG, param, 0]);
        let mut remaining = TOTAL_KEYS;
        // we need 3 chunks to set all keys
        for i in 0..3 {
            keys_packet[4] = i;
            let len = remaining.min(MAX_KEYS_PER_PACKET);
            keys_packet[5..5+len].fill(val);
            keys_packet[5+len..].fill(0);
            remaining -= len;

            packets.push(keys_packet);
        }
    }
    // Another sync packet
    packets.push(sync_packet);

    packets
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
    let packets = build_packets(profile);
    for packet in packets {
        if let Err(err) = device.write(&packet) {
            eprintln!("Error writing to device: {err}");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(WRITE_DELAY_MS));
    }
    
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
        .filter(|d| 0xFF00 <= d.usage_page() || d.interface_number() == 1)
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
        Command::Toggle | Command::Profile(_) => {
            apply_profile(profile);
            println!("{}", profile);
        }
    }
}
